# Nido roadmap

Nido's next milestone is a Windows desktop that stays sharp as the user moves between Mac displays and whose performance can be measured on the same workload. The milestones below are in priority order. Release dates will follow validation on real hardware.

| Milestone | Status | Acceptance criteria |
| --- | --- | --- |
| 1. Boot and control Windows | Verified baseline | Boot Windows 11 ARM64 from its persistent disk, pause and resume execution, and request a guest shutdown. Reject concurrent opens of the same VM directory. |
| 2. Validate display and desktop integration | Next | Move a signed-in session between a Retina panel and a 1080p monitor. Record the resolution Windows reports before and after the move, then return to windowed mode. Repeat after reboot and verify text copy/paste in both directions and read/write access to the selected shared folder. Record frame-time percentiles and input latency for a repeatable desktop workload. |
| 3. Add safe recovery | Planned | Create a backup of a powered-off VM's disk, firmware variables, and TPM state. Restore it into a separate directory, boot it, and verify a known file. Report an interrupted backup without offering it as a valid restore point. |
| 4. Manage multiple VMs and resources | Planned | Create and reopen two independent VM profiles from the app. Persist CPU and RAM settings per VM, show disk capacity and host space used, and verify a supported disk expansion on a recoverable test VM. |
| 5. Evaluate accelerated graphics | Experimental | On a separate Windows installation, identify the hardware adapter, render and read back a Direct3D 11 test image, and compare frame times with the 2D profile at equal resolution. Keep the existing desktop profile available during testing. |
| 6. Distribute a macOS release | Planned | Build a versioned app on a clean Mac, document runtime dependencies and third-party notices, sign and notarize the distribution, and verify installation and upgrade while preserving an existing VM. |

## Evidence for the next milestone

Single-screen resizing already works. Windows reported 1920 × 1080 after a change from 1280 × 720, and Nido displayed 3024 × 1900 in full screen on the test Mac's built-in display. The remaining display work covers transitions between physical monitors, recovery after restart, and performance under load. Those checks should use the same Windows build, application, CPU count, RAM, and guest resolution so the results are comparable.

For installation instructions and current limitations, see the [README](README.md).
