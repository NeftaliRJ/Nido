mod firmware;
use std::{ffi::c_void, io, ptr::null_mut};

#[link(name = "Hypervisor", kind = "framework")]
extern "C" {
    fn hv_vm_create(config: *mut c_void) -> u32;
    fn hv_vm_destroy() -> u32;
    fn hv_vm_map(page: *const Page, address: u64, size: usize, flags: u64) -> u32;
    fn hv_vcpu_create(cpu: *mut u64, exit: *mut *mut Exit, config: *mut c_void) -> u32;
    fn hv_vcpu_destroy(cpu: u64) -> u32;
    fn hv_vcpu_set_reg(cpu: u64, reg: u32, value: u64) -> u32;
    fn hv_vcpu_get_reg(cpu: u64, reg: u32, value: *mut u64) -> u32;
    fn hv_vcpu_run(cpu: u64) -> u32;
}

// Initial fields of hv_vcpu_exit_t on Apple Silicon.
#[repr(C)]
struct Exit {
    reason: u32,
    syndrome: u64,
}

#[repr(C, align(16384))]
struct Page([u32; 4096]);

// ADD X0, X0, #1 ; HVC #0 ; B back to ADD.
static PROGRAM: Page = {
    let mut words = [0; 4096];
    words[0] = 0x91000400;
    words[1] = 0xd4000002;
    words[2] = 0x17fffffe;
    Page(words)
};

fn check(operation: &str, code: u32) -> io::Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "{operation} falló (HVF {code:#x})"
        )))
    }
}

// All vCPU operations run on the creating thread. Exit belongs to HVF
// and is read only between hv_vcpu_run and hv_vcpu_destroy.
unsafe fn execute(page: &Page, cpu: u64, exit: *mut Exit, automatic: bool) -> io::Result<()> {
    const X0: u32 = 0;
    const PC: u32 = 31;
    const CPSR: u32 = 34;
    const BASE: u64 = 0x40000000;
    check("Mapear código RX", hv_vm_map(page, BASE, 16384, 5))?;
    check("Inicializar EL1", hv_vcpu_set_reg(cpu, CPSR, 0x3c5))?;
    check("Inicializar PC", hv_vcpu_set_reg(cpu, PC, BASE))?;
    check("Inicializar X0", hv_vcpu_set_reg(cpu, X0, 0))?;
    for expected in 1u64.. {
        check("Ejecutar", hv_vcpu_run(cpu))?;
        if (*exit).reason != 1 || (*exit).syndrome >> 26 & 63 != 0x16 {
            return Err(io::Error::other("Salida inesperada de la CPU virtual"));
        }
        let mut value = 0;
        check("Leer contador", hv_vcpu_get_reg(cpu, X0, &mut value))?;
        if value != expected {
            return Err(io::Error::other("El contador perdió continuidad"));
        }
        println!("VM en pausa · contador ARM64 = {value}");
        if automatic {
            if expected == 3 {
                break;
            }
        } else {
            println!("Enter para reanudar · q + Enter para detener");
            let mut line = String::new();
            if io::stdin().read_line(&mut line)? == 0 || line.trim() == "q" {
                break;
            }
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if matches!(
        args.first().map(String::as_str),
        Some("uefi" | "probar-uefi" | "windows")
    ) {
        return firmware::run(&args);
    }
    let automatic = args == ["--prueba"];
    if !args.is_empty() && !automatic {
        return Err(io::Error::other(
            "Uso: nido [--prueba] | nido uefi|probar-uefi CARPETA_VM | nido windows CARPETA_VM [ISO_ARM64]",
        ));
    }
    unsafe {
        check("Crear VM", hv_vm_create(null_mut()))?;
        let page = Box::new(Page(PROGRAM.0));
        let mut cpu = 0;
        let mut exit = null_mut();
        let result =
            check("Crear CPU", hv_vcpu_create(&mut cpu, &mut exit, null_mut())).and_then(|()| {
                let run = execute(&page, cpu, exit, automatic);
                run.and(check("Liberar CPU", hv_vcpu_destroy(cpu)))
            });
        result.and(check("Liberar VM", hv_vm_destroy()))?;
    }
    println!("VM detenida y recursos liberados.");
    Ok(())
}
