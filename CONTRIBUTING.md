# Contributing to Nido

Thanks for your interest! Bug reports, test results on different Macs, ideas and pull requests are all welcome.

## Ground rules

Every change to Nido should follow these principles:

- **The user's data comes first.** Never change a VM's disk, UEFI variables or TPM state without the user asking for it. New features must keep existing VM directories working.
- **No telemetry.** Nido must not contact the network at runtime. Downloads at build time are pinned to exact versions and checked against a SHA-256 hash.
- **Small and inspectable.** Prefer system frameworks and the tools already in use (QEMU, swtpm, rclone). A new dependency needs a strong reason and must be pinned.
- **Measure, don't guess.** Performance and display changes should include before/after numbers taken with the same Windows build, CPU count, RAM and guest resolution (see the [roadmap](ROADMAP.md)).
- **Keep the patch small.** Changes to QEMU live in `macos/nido-cocoa.patch`. Keep them minimal so they're easy to rebase onto new QEMU releases.

## Getting started

You need an Apple silicon Mac with macOS 13+, the Command Line Tools, Rust 1.89+ and Homebrew.

```sh
brew install qemu swtpm libslirp meson ninja pkgconf
./scripts/build-engine.sh     # optional if you only touch the app or the CLI
./scripts/build-app.sh
open build/Nido.app
```

## Pull requests

1. Open an issue first for larger changes, so we can agree on the approach.
2. Keep each PR focused on one thing.
3. Make sure these pass:

   ```sh
   cargo fmt --check
   cargo test --locked
   build/Nido.app/Contents/Resources/nido --prueba
   build/Nido.app/Contents/Resources/nido probar-uefi "$(mktemp -d)"
   ```

4. Write new UI strings in English with `L(@"…")` and add their Spanish translation to `Localization/es.lproj/Localizable.strings`.
5. If your change affects Windows itself (display, clipboard, sharing, drivers), describe how you tested it in the guest.

## Reporting bugs

Please include:

- Your Mac model, macOS version and Windows build
- Whether you're using the patched engine (`build-engine.sh`) or Homebrew's QEMU
- The relevant log from `~/Library/Logs/Nido/`

Remove any personal data from logs before sharing them. Never attach VM disks, TPM state or license keys.
