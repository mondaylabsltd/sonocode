## SonoCode <version>

SonoCode sends a file from one device's loudspeaker to another device's microphone: the sender plays a soft, dreamy melody and the receiver rebuilds the file byte for byte. No Wi-Fi, no Bluetooth, no pairing, no account; nothing is uploaded.

The desktop app sends files and typed messages and receives them with the computer's microphone. It transfers with the website at https://sonocode.link and with the phone apps.

## Downloads

| System | File |
|---|---|
| macOS (Apple silicon and Intel) | `SonoCode-<version>-macos-universal.dmg` — signed and notarized; `-arm64` / `-x86_64` images are smaller |
| Windows 10/11 (x86_64) | `SonoCode-<version>-windows-x86_64.zip` — unzip and run `SonoCode.exe` |
| Linux (x86_64, aarch64) | `SonoCode-<version>-linux-<arch>.tar.gz` — see `README.txt` inside (Vulkan, Wayland or X11, ALSA) |

The Windows build is not code-signed yet, so SmartScreen warns on first launch: choose "More info" > "Run anyway". The desktop audio paths (CoreAudio, WASAPI, ALSA) are new; reports of sound that does not play or a microphone that does not open are welcome.

Checksums: `SHA256SUMS` (Windows, Linux) and `SHA256SUMS-macos` (macOS images, attached by hand after signing).
