SonoCode for Linux
==================

Run ./sonocode. The app needs a Vulkan driver (mesa-vulkan-drivers or your GPU vendor's)
and a Wayland or X11 session.

To add it to your applications menu:

  install -Dm755 sonocode ~/.local/bin/sonocode
  install -Dm644 ltd.mondaylabs.sonocode.desktop ~/.local/share/applications/ltd.mondaylabs.sonocode.desktop
  install -Dm644 ltd.mondaylabs.sonocode.png ~/.local/share/icons/hicolor/256x256/apps/ltd.mondaylabs.sonocode.png

Sound goes through ALSA (PipeWire and PulseAudio provide an ALSA device on most
distributions): sending plays on the default output, receiving listens on the default input.
Source and other platforms: https://sonocode.link
