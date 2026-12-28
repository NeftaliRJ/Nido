<div align="center">

<img src="assets/icon.png" width="160" alt="Nido app icon">

# Nido

**An open-source way to run Windows on your Mac.**<br>
Windows 11 ARM64 in a native Mac window, on Apple silicon, built on QEMU and Apple's Hypervisor.framework.

<p>
  <img src="https://img.shields.io/badge/macOS-13%2B-000000?logo=apple&logoColor=white" alt="macOS 13+">
  <img src="https://img.shields.io/badge/Apple%20silicon-required-555555?logo=apple&logoColor=white" alt="Apple silicon required">
  <img src="https://img.shields.io/badge/Rust-1.89%2B-CE422B?logo=rust&logoColor=white" alt="Rust 1.89+">
  <img src="https://img.shields.io/badge/guest-Windows%2011%20ARM64-0078D4" alt="Windows 11 ARM64 guest">
  <img src="https://img.shields.io/badge/status-prototype-F2BC72" alt="Prototype">
  <img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license">
</p>

<p>
  <a href="https://portfolio.neftalirj.com/projects/nido"><b>Project page and demo</b></a> ·
  <a href="#features">Features</a> ·
  <a href="#install">Install</a> ·
  <a href="#install-windows">Install Windows</a> ·
  <a href="#command-line">CLI</a> ·
  <a href="#development">Development</a> ·
  <a href="ROADMAP.md">Roadmap</a>
</p>

</div>

> [!WARNING]
> Nido is a **working prototype** distributed as source. It boots and runs Windows every day, but it is not yet a drop-in replacement for commercial virtualization apps. See the [roadmap](ROADMAP.md) for what's next.

## Why Nido?

Running Windows on an Apple silicon Mac usually means a paid, closed-source subscription app. The open alternatives are powerful but general-purpose, so getting a sharp, resizable Windows desktop takes a lot of manual tuning.

Nido (Spanish for *nest*) focuses on one job: **a Windows desktop that feels at home on your Mac.** Install Windows from your own ISO, resize the window without losing text clarity, share text and files between both systems, and always know where your VM's data lives. Every part of it is open source and can be inspected and built on your own machine.

## Features

| Feature | What it does |
|---|---|
| **Native Mac window** | A small Cocoa app starts, pauses, resumes and shuts down Windows. The desktop runs in a native window with full-screen support. |
| **Hardware virtualization** | Guest code runs directly on the CPU through Apple's Hypervisor.framework via QEMU, with no emulation of the instruction set. |
| **Dynamic resolution** | With the VirtIO display driver and the included guest agent, Windows follows the window size: verified live from 1280 × 720 to 1920 × 1080, and up to 3024 × 1900 in full screen on a Retina display. |
| **Shared folder** | Pick a Mac folder that Windows can read and write over WebDAV. Traffic goes through a private Unix socket on the Mac. |
| **Clipboard** | Copy and paste text in both directions using the SPICE guest agent. |
| **TPM and UEFI** | Each VM has its own UEFI variables and a software TPM (swtpm), as required by Windows 11. |
| **Your data, in one place** | Every VM is a plain directory containing its disk, firmware variables and TPM state. Nido locks it while the VM is running so two sessions can't open it at once. |
| **English and Spanish** | The app follows your macOS language. |
| **Scriptable** | The same engine is available as a command-line tool to manage separate VM directories. |

**Current limits:** a single virtual screen with 2D VirtIO graphics (Direct3D acceleration is experimental and not included), and a fixed VM size in the app (4 vCPUs, 4 GiB RAM, 80 GiB disk). Frame pacing and input latency have not been measured yet.

## Install

Nido is built from source. You need:

- A Mac with **Apple silicon** running **macOS 13 Ventura or later**
- Apple's **Command Line Tools** (`xcode-select --install`)
- **Rust 1.89 or later** ([rustup.rs](https://rustup.rs))
- **[Homebrew](https://brew.sh)**

```sh
git clone https://github.com/NeftaliRJ/nido.git
cd nido
brew install qemu swtpm libslirp meson ninja pkgconf
./scripts/build-engine.sh      # builds QEMU with Nido's window changes
./scripts/build-app.sh         # builds and signs build/Nido.app
open build/Nido.app
```

Then copy it to your Applications folder:

```sh
cp -R build/Nido.app /Applications/
```

The engine script downloads pinned QEMU and SPICE protocol sources, verifies their SHA-256 hashes, applies Nido's Cocoa patch and builds QEMU. The app script creates a locally signed bundle; run it on the same Mac where you installed the dependencies.

> [!TIP]
> If you only want to work on the app or the Rust CLI, you can skip `build-engine.sh`. Nido then uses Homebrew's QEMU with its standard window behavior.

## Install Windows

1. Download the [Windows 11 ARM64 ISO from Microsoft](https://www.microsoft.com/software-download/windows11arm64). You need your own Windows license.
2. In Nido, click **Start Windows**, choose the ISO and complete Windows Setup. The default VM has 4 virtual CPUs, 4 GiB of RAM and a disk that grows on demand up to 80 GiB.
3. On later starts, Nido opens the disk in `~/Library/Application Support/Nido/Windows11`.

> [!IMPORTANT]
> To back up a VM, shut it down and copy its disk, UEFI variables and `tpm2` directory **together**. A disk restored without its matching TPM state may not boot.

The network adapter uses VirtIO. If Windows Setup asks for a network driver, attach the ARM64 NetKVM driver directory as read-only installation media with the [command line](#command-line), then select its INF file in Windows. Driver packages come from the [virtio-win project](https://github.com/virtio-win/virtio-win-pkg-scripts).

### Enable dynamic resolution

Windows Setup starts with a basic display. To resize Windows live on a single virtual screen, copy the signed ARM64 **viogpudo** display driver and both files from [`guest/windows`](guest/windows/) into the guest.

1. From an elevated Windows terminal, install the driver. Adjust the drive and path to your installation media:

   ```powershell
   pnputil /add-driver "D:\drivers\viogpudo.inf" /install
   ```

2. Sign in as the user who will use the desktop. From the folder with the C# source and the installer, run:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File .\Instalar-Pantalla.ps1
   ```

   The installer builds the display agent locally and registers it to run when that user signs in.

3. Shut down Windows. On the Mac, turn on the VirtIO display for that VM:

   ```sh
   touch "$HOME/Library/Application Support/Nido/Windows11/video-virtio"
   ```

4. Start Windows, sign in and resize the window. The window subtitle shows the guest resolution. Adjust text size separately in Windows Display settings.

To check the active mode inside Windows:

```powershell
Get-CimInstance Win32_VideoController |
    Select-Object Name, CurrentHorizontalResolution, CurrentVerticalResolution
```

To go back to the basic display, shut down Windows and delete the `video-virtio` file from the VM directory.

### Share files and copy text

Install `rclone` with Homebrew to enable folder sharing. With the VM shut down, choose a Mac folder that Windows may read and write:

```sh
vm="$HOME/Library/Application Support/Nido/Windows11"
mkdir -p "$HOME/Documents/Windows" "$vm"
printf '%s\n' "$HOME/Documents/Windows" > "$vm/shared-folder.txt"
```

With the Windows WebDAV client running, open `http://10.0.2.4/Windows/`, or map it to a drive:

```bat
net use W: \\10.0.2.4@80\DavWWWRoot\Windows
```

Delete `shared-folder.txt` before the next boot to turn sharing off.

Two-way text clipboard needs the ARM64 **vioser** driver and the **SPICE guest agent** inside Windows.

## Command line

The app bundle includes the `nido` engine, which you can use directly:

```sh
vm="$HOME/Library/Application Support/Nido/Windows11"
cli="$PWD/build/Nido.app/Contents/Resources/nido"

# First boot with an installer and optional read-only driver media
NIDO_GUEST_TOOLS="/path/to/arm64-drivers" "$cli" windows "$vm" "/path/to/windows11-arm64.iso"

# Boot the installed system
"$cli" windows "$vm"
```

While the VM is running, type a key and press <kbd>Return</kbd>:

| Key | Action |
|---|---|
| <kbd>p</kbd> | Pause the VM |
| <kbd>r</kbd> | Resume the VM |
| <kbd>a</kbd> | Ask Windows to shut down |

| Variable | Purpose |
|---|---|
| `NIDO_GUEST_TOOLS` | Folder attached to the guest as read-only driver media |
| `NIDO_DISPLAY_ENGINE` | Path to a different `qemu-system-aarch64` |
| `NIDO_QEMU_PREFIX` | Custom QEMU prefix; must contain `bin/qemu-img` and the firmware in `share/qemu` |
| `NIDO_SWTPM` | Path to a different `swtpm` binary |
| `NIDO_WEBDAV` | Path to a different `rclone` binary for folder sharing |

Each VM gets its own directory, and Nido locks it while the VM is running.

## Where your data lives

| Path | Contents |
|---|---|
| `~/Library/Application Support/Nido/Windows11/` | The VM used by the app: disk (`windows.qcow2`), UEFI variables (`windows-vars.fd`), TPM state (`tpm2/`) and option files |
| `…/Windows11/video-virtio` | If present, use the VirtIO display (dynamic resolution) |
| `…/Windows11/shared-folder.txt` | If present, the Mac folder shared with Windows |
| `~/Library/Logs/Nido/` | Startup logs from the app |

Nido does not include analytics or telemetry. It does not download anything when it runs. Only `build-engine.sh` fetches source code, and it checks the hashes of the pinned QEMU and SPICE protocol releases.

## Development

```sh
cargo fmt --check
cargo test --locked
build/Nido.app/Contents/Resources/nido --prueba                      # run code on a virtual ARM CPU
build/Nido.app/Contents/Resources/nido probar-uefi "$(mktemp -d)"   # boot UEFI, then pause and resume
```

The last two checks don't need a Windows ISO. The first runs a short instruction sequence on a virtual ARM64 CPU through Hypervisor.framework. The second boots UEFI firmware through QEMU and tests pause and resume.

<details>
<summary><b>Project layout</b></summary>

```
src/
├── main.rs          CLI entry point and Hypervisor.framework self-test
└── firmware.rs      VM directory, QEMU launch, UEFI/TPM, display, sharing and control
macos/
├── Nido.m           Cocoa app: window, start/pause/shut down, logs
├── Info.plist       App bundle metadata
├── hv.plist         Hypervisor entitlement used for signing
├── nido-cocoa.patch Changes to QEMU's Cocoa window (dynamic resolution, full screen)
└── NOTICE           Upstream copyright for the patched QEMU code
guest/windows/       Display agent (C#) and its installer for the Windows guest
scripts/             build-engine.sh (QEMU) and build-app.sh (Nido.app)
Localization/        en.lproj and es.lproj string tables for the app
assets/              App icon
```

</details>

### Translations

UI strings are written in English in `macos/Nido.m`, wrapped in `L(@"…")`. To add a language, create `Localization/<code>.lproj/Localizable.strings` using `es.lproj` as a template and add the code to `CFBundleLocalizations` in `macos/Info.plist`.

## Project page and related apps

See the [Nido project page](https://portfolio.neftalirj.com/projects/nido) for a video demo and an overview. Other open source Mac apps by the same author:

- [SwissKit](https://github.com/NeftaliRJ/SwissKit): private image and document tools for Mac
- [Action123](https://github.com/NeftaliRJ/action123): screen recorder with automatic zooms and an MCP server
- [PaceBar](https://github.com/NeftaliRJ/PaceBar): AI coding usage in the Mac menu bar

## Contributing

Issues and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) and the [roadmap](ROADMAP.md) for the current priorities.

## License

Nido's original code is available under the [MIT License](LICENSE). The Cocoa changes keep the [upstream copyright notice](macos/NOTICE). QEMU and its dependencies keep their own licenses.

Windows, a Windows license and third-party guest drivers must be obtained separately. Nido is not affiliated with Microsoft.
