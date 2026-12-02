# Linux Setup

System packages and kernel module configuration required to build and run Chalkcam.

## System packages

Minimum versions: GTK 4.12, GStreamer 1.22. Building the `v4l` bindings also requires libclang.

### Arch Linux

```bash
sudo pacman -S clang gtk4 gstreamer gst-plugins-base gst-plugins-good v4l2loopback-dkms linux-headers
```

### Debian / Ubuntu

```bash
sudo apt install libclang-dev libgtk-4-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
    gstreamer1.0-plugins-good v4l2loopback-dkms v4l2loopback-utils
```

### Fedora

```bash
sudo dnf install clang-devel gtk4-devel gstreamer1-devel gstreamer1-plugins-base-devel \
    gstreamer1-plugins-good
```

For v4l2loopback on Fedora, enable RPM Fusion and install:

```bash
sudo dnf install akmod-v4l2loopback
```

## v4l2loopback setup

### Loading the module

```bash
sudo modprobe v4l2loopback devices=1 video_nr=10 card_label="Chalkcam" exclusive_caps=1
```

- `exclusive_caps=1` is required for Chrome/Chromium to list the device as a camera.
- With `exclusive_caps=1`, the device only appears as a camera once a producer starts writing.
  This is why Chalkcam begins emitting frames immediately on startup (FR-05).

### Persistent configuration

To load the module automatically at boot, create two files:

**/etc/modules-load.d/v4l2loopback.conf**

```
v4l2loopback
```

**/etc/modprobe.d/v4l2loopback.conf**

```
options v4l2loopback devices=1 video_nr=10 card_label="Chalkcam" exclusive_caps=1
```

### Secure Boot

If your system uses Secure Boot, the DKMS-built `v4l2loopback` module must be signed
with a Machine Owner Key (MOK) enrolled in the firmware. Most distributions prompt for
this during DKMS installation. If the module fails to load with a "Required key not
available" error, consult your distribution's documentation on signing DKMS modules.

### Note on Meet self-view

Google Meet mirrors the self-view for the person broadcasting. Text and annotations
will appear reversed only in your own preview. Other participants see the image
correctly (not mirrored).
