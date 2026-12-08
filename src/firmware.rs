use serde_json::{json, Value};
use std::{
    env,
    fs::{self, File},
    io::{self, BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process::{Child, Command},
    thread::sleep,
    time::{Duration, Instant},
};
use tempfile::{Builder, NamedTempFile};

fn err(s: impl Into<String>) -> io::Error {
    io::Error::other(s.into())
}

struct Engine(Child);
impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Monitor(BufReader<UnixStream>);
impl Monitor {
    fn message(&mut self) -> io::Result<Value> {
        let mut line = String::new();
        if self.0.read_line(&mut line)? == 0 {
            return Err(err("QMP desconectado"));
        }
        Ok(serde_json::from_str(&line)?)
    }
    fn command(&mut self, name: &str) -> io::Result<Value> {
        writeln!(self.0.get_mut(), "{}", json!({"execute":name}))?;
        loop {
            let reply = self.message()?;
            if let Some(v) = reply.get("return") {
                return Ok(v.clone());
            }
            if let Some(e) = reply.get("error") {
                return Err(err(e.to_string()));
            }
        }
    }
    fn confirm(&mut self, state: &str) -> io::Result<()> {
        let reply = self.command("query-status")?;
        if reply["status"] != state {
            return Err(err(format!("Estado inesperado: {reply}")));
        }
        Ok(())
    }
}

fn prefix() -> io::Result<PathBuf> {
    if let Some(p) = env::var_os("NIDO_QEMU_PREFIX") {
        return fs::canonicalize(p);
    }
    let prefix = PathBuf::from("/opt/homebrew/opt/qemu");
    if prefix.join("bin/qemu-system-aarch64").is_file() {
        return fs::canonicalize(prefix);
    }
    Err(err("Instala QEMU o configura NIDO_QEMU_PREFIX"))
}

fn initialize(
    dir: &Path,
    name: &str,
    make: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let dest = dir.join(name);
    if dest.is_file() {
        return Ok(());
    }
    let tmp = NamedTempFile::new_in(dir)?;
    make(tmp.path())?;
    tmp.persist_noclobber(dest)?;
    Ok(())
}

fn start_tpm(dir: &Path, socket: &Path) -> io::Result<Engine> {
    let binary = env::var_os("NIDO_SWTPM").unwrap_or_else(|| "swtpm".into());
    fs::create_dir_all(dir.join("tpm2"))?;
    let mut tpm = Engine(
        Command::new(binary)
            .current_dir(dir)
            .args([
                "socket",
                "--tpm2",
                "--tpmstate",
                "dir=tpm2,mode=0600",
                "--ctrl",
                &format!("type=unixio,path={},mode=0600", socket.display()),
                "--terminate",
            ])
            .spawn()?,
    );
    let start = Instant::now();
    while !socket.exists() {
        if tpm.0.try_wait()?.is_some() || start.elapsed().as_secs() >= 5 {
            return Err(err("Falló el arranque del TPM"));
        }
        sleep(Duration::from_millis(25));
    }
    Ok(tpm)
}

// WebDAV is reachable only over a private Unix socket forwarded by SLIRP.
fn start_share(dir: &Path, socket: &Path) -> io::Result<Option<Engine>> {
    let config = dir.join("shared-folder.txt");
    if !config.try_exists()? {
        return Ok(None);
    }
    let root = fs::canonicalize(fs::read_to_string(config)?.trim())?;
    if !root.is_dir() {
        return Err(err("La carpeta compartida debe ser un directorio"));
    }
    let binary = env::var_os("NIDO_WEBDAV").unwrap_or_else(|| "rclone".into());
    let mut server = Engine(
        Command::new(binary)
            .args(["serve", "webdav", "--config", "/dev/null", "--addr"])
            .arg(format!("unix://{}", socket.display()))
            .args([
                "--baseurl",
                "Windows",
                "--dir-cache-time",
                "1s",
                "--log-level",
                "ERROR",
            ])
            .arg(root)
            .spawn()?,
    );
    let start = Instant::now();
    while !socket.exists() {
        if server.0.try_wait()?.is_some() || start.elapsed().as_secs() >= 8 {
            return Err(err("No se pudo abrir la carpeta compartida"));
        }
        sleep(Duration::from_millis(25));
    }
    Ok(Some(server))
}

pub fn run(args: &[String]) -> io::Result<()> {
    let windows = args[0] == "windows";
    if !(args.len() == 2 || (windows && args.len() == 3)) {
        return Err(err(
            "Uso: nido uefi|probar-uefi CARPETA_VM o nido windows CARPETA_VM [ISO_ARM64]",
        ));
    }
    let test = args[0] == "probar-uefi";
    let dir = Path::new(&args[1]);
    let iso = args.get(2).map(fs::canonicalize).transpose()?;
    if let Some(path) = &iso {
        if !path.is_file() || path.metadata()?.len() < 32768 {
            return Err(err("Selecciona un archivo ISO de instalación ARM64"));
        }
    }
    fs::create_dir_all(dir)?;
    let lock = File::options()
        .create(true)
        .append(true)
        .open(dir.join("nido.lock"))?;
    lock.try_lock()
        .map_err(|e| err(format!("VM ocupada o inaccesible: {e}")))?;
    let prefix = prefix()?;
    let data = prefix.join("share/qemu");
    let vars = if windows {
        "windows-vars.fd"
    } else {
        "variables.fd"
    };
    let disk = if windows {
        "windows.qcow2"
    } else {
        "disco.qcow2"
    };
    if windows && iso.is_none() && !dir.join(disk).is_file() {
        return Err(err("Para crear la VM indica la ISO ARM64"));
    }
    initialize(dir, vars, |p| {
        fs::copy(data.join("edk2-arm-vars.fd"), p).map(|_| ())
    })?;
    initialize(dir, disk, |p| {
        let status = Command::new(prefix.join("bin/qemu-img"))
            .args(["create", "-q", "-f", "qcow2"])
            .arg(p)
            .arg(if windows { "80G" } else { "1G" })
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(err("Falló la creación del disco"))
        }
    })?;
    let runtime = Builder::new().prefix("nido-").tempdir_in("/tmp")?;
    let socket = runtime.path().join("qmp");
    let serial = runtime.path().join("serial");
    let tpm_socket = runtime.path().join("tpm");
    let _tpm = if windows {
        Some(start_tpm(dir, &tpm_socket)?)
    } else {
        None
    };
    let share_socket = runtime.path().join("documentos");
    let share = if windows {
        start_share(dir, &share_socket)?
    } else {
        None
    };
    let network = if share.is_some() {
        format!(
            "user,id=lan,guestfwd=tcp:10.0.2.4:80-cmd:/usr/bin/nc -U {}",
            share_socket.display()
        )
    } else {
        "user,id=lan".to_string()
    };
    let bundled_engine = env::current_exe()?
        .parent()
        .and_then(Path::parent)
        .map(|contents| contents.join("Helpers/qemu-system-aarch64"));
    let display_engine = env::var_os("NIDO_DISPLAY_ENGINE")
        .map(PathBuf::from)
        .or_else(|| bundled_engine.filter(|path| path.is_file()))
        .unwrap_or_else(|| prefix.join("bin/qemu-system-aarch64"));
    let dynamic_display = windows && iso.is_none() && dir.join("video-virtio").is_file();
    let mut command = Command::new(display_engine);
    command.env(
        "NIDO_DYNAMIC_DISPLAY",
        if dynamic_display { "1" } else { "0" },
    );
    command.current_dir(dir).arg("-L").arg(&data).args([
        "-machine",
        "virt,accel=hvf",
        "-cpu",
        "host",
        "-m",
        if windows { "4096" } else { "512" },
        "-smp",
        if windows { "4" } else { "2" },
        "-nodefaults",
        "-nic",
        "none",
        "-S",
        "-drive",
        &format!(
            "if=pflash,format=raw,readonly=on,file={}",
            data.join("edk2-aarch64-code.fd")
                .display()
                .to_string()
                .replace(",", ",,")
        ),
        "-drive",
        &format!("if=pflash,format=raw,file={vars}"),
        "-drive",
        &format!("if=none,id=os,format=qcow2,file={disk}"),
        "-device",
        "nvme,drive=os,serial=NIDO01",
        "-device",
        if windows {
            if dynamic_display {
                "virtio-gpu-pci,edid=on,xres=1600,yres=1000"
            } else {
                "ramfb"
            }
        } else {
            "virtio-gpu-pci"
        },
        "-device",
        "qemu-xhci",
        "-device",
        "usb-kbd",
        "-device",
        "usb-tablet",
        "-display",
        if test {
            "none"
        } else {
            "cocoa,zoom-to-fit=on,zoom-interpolation=on"
        },
        "-serial",
        &format!("file:{}", serial.display()),
        "-qmp",
        &format!("unix:{},server=on,wait=off", socket.display()),
    ]);
    if windows {
        command.args([
            "-chardev",
            &format!("socket,id=tpmchar,path={}", tpm_socket.display()),
            "-tpmdev",
            "emulator,id=tpm0,chardev=tpmchar",
            "-device",
            "tpm-tis-device,tpmdev=tpm0,ppi=off",
            "-netdev",
            &network,
            "-device",
            "virtio-net-pci,netdev=lan,romfile=",
            "-name",
            "Windows 11 - Nido",
            "-device",
            "virtio-serial-pci,id=nido_serial",
            "-chardev",
            "qemu-vdagent,id=nido_clip,clipboard=on,mouse=off",
            "-device",
            "virtserialport,bus=nido_serial.0,chardev=nido_clip,name=com.redhat.spice.0",
        ]);
    }
    if windows {
        if let Some(tools) = env::var_os("NIDO_GUEST_TOOLS") {
            let media = fs::canonicalize(tools)?;
            let path = media
                .to_str()
                .ok_or_else(|| err("La ruta del medio debe ser UTF-8"))?
                .replace(",", ",,");
            command.args([
                "-drive",
                &format!("if=none,id=nido_tools,format=raw,readonly=on,file=fat:ro:{path}"),
                "-device",
                "usb-storage,drive=nido_tools,removable=on",
            ]);
        }
    }
    if let Some(image) = iso {
        let filename = image
            .to_str()
            .ok_or_else(|| err("La ruta de la ISO debe ser UTF-8"))?
            .replace(",", ",,");
        command.args([
            "-drive",
            &format!("if=none,id=installer,media=cdrom,format=raw,readonly=on,file={filename}"),
            "-device",
            "usb-storage,drive=installer,bootindex=1",
        ]);
    }
    let mut engine = Engine(command.spawn()?);
    let start = Instant::now();
    let stream = loop {
        if let Ok(s) = UnixStream::connect(&socket) {
            break s;
        }
        if engine.0.try_wait()?.is_some() || start.elapsed().as_secs() > 10 {
            return Err(err("QEMU no abrió QMP"));
        }
        sleep(Duration::from_millis(50));
    };
    stream.set_read_timeout(Some(Duration::from_secs(8)))?;
    let mut qmp = Monitor(BufReader::new(stream));
    if qmp.message()?.get("QMP").is_none() {
        return Err(err("Saludo QMP inválido"));
    }
    qmp.command("qmp_capabilities")?;
    qmp.command("cont")?;
    qmp.confirm("running")?;
    if test {
        loop {
            let bytes = fs::read(&serial)?;
            let log = String::from_utf8_lossy(&bytes);
            if let Some(line) = log.lines().find(|l| {
                l.contains("UEFI firmware (version")
                    || l.contains("BdsDxe")
                    || l.contains("UEFI Interactive Shell")
                    || l.contains("EDK II")
            }) {
                println!("Firmware: {line}");
                break;
            }
            if engine.0.try_wait()?.is_some() || start.elapsed().as_secs() > 40 {
                return Err(err(format!("Sin señal UEFI: {log}")));
            }
            sleep(Duration::from_millis(100));
        }
        qmp.command("stop")?;
        qmp.confirm("paused")?;
        qmp.command("cont")?;
        qmp.confirm("running")?;
    } else {
        println!("En ejecución");
        println!("p para pausar, r para reanudar, a para solicitar apagado y q para cortar la alimentación.");
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in io::stdin().lock().lines() {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        loop {
            if let Some(status) = engine.0.try_wait()? {
                return if status.success() {
                    Ok(())
                } else {
                    Err(err(status.to_string()))
                };
            }
            let line = match rx.recv_timeout(Duration::from_millis(250)) {
                Ok(line) => line?,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            };
            match line.trim() {
                "p" => {
                    qmp.command("stop")?;
                    qmp.confirm("paused")?;
                    println!("En pausa");
                }
                "r" => {
                    qmp.command("cont")?;
                    qmp.confirm("running")?;
                    println!("En ejecución");
                }
                "a" => {
                    qmp.command("system_powerdown")?;
                    println!("Apagado solicitado");
                }
                "q" => break,
                _ => println!("Usa p, r, a o q."),
            }
        }
    }
    if engine.0.try_wait()?.is_some_and(|s| s.success()) {
        return Ok(());
    }
    qmp.command("quit")?;
    let end = Instant::now();
    loop {
        if let Some(status) = engine.0.try_wait()? {
            return if status.success() {
                println!("QEMU cerrado.");
                Ok(())
            } else {
                Err(err(status.to_string()))
            };
        }
        if end.elapsed().as_secs() > 5 {
            return Err(err("QEMU tardó en cerrar"));
        }
        sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_initialization_can_be_retried_without_publishing_partial_state() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path();
        let result = initialize(path, "vars", |temp| {
            fs::write(temp, b"incomplete")?;
            Err(io::Error::other("interrupted"))
        });
        assert!(result.is_err());
        assert!(!path.join("vars").exists());
        initialize(path, "vars", |temp| fs::write(temp, b"complete")).unwrap();
        assert_eq!(fs::read(path.join("vars")).unwrap(), b"complete");
    }

    #[test]
    fn subsequent_launch_keeps_existing_vm_data() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path();
        fs::write(path.join("disk"), b"existing disk").unwrap();
        initialize(path, "disk", |_| panic!("existing disk was reinitialized")).unwrap();
        assert_eq!(fs::read(path.join("disk")).unwrap(), b"existing disk");
    }
}
