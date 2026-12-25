# RYZ RGB v4.0

<p align="center">
  <img src="assets/logo.png" alt="RYZ RGB" width="96" />
</p>

<p align="center">
  <strong>GPU-Accelerated Native Rust &amp; GPUI RGB Controller + Thermalright LCD Cooler Studio</strong>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Version-v4.0.0-00e65c?style=for-the-badge" alt="Version v4.0.0" />
  <img src="https://img.shields.io/badge/Rust-Edition%202024-DEA584?style=for-the-badge&logo=rust" alt="Rust Edition 2024" />
  <img src="https://img.shields.io/badge/UI-GPUI%200.3%20%2F%20DirectX%2011-0078D7?style=for-the-badge" alt="GPUI 0.3 DirectX 11" />
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20x64-10B981?style=for-the-badge" alt="Windows 10/11 x64" />
  <img src="https://img.shields.io/badge/License-MIT-blue?style=for-the-badge" alt="MIT License" />
</p>

---

## Overview

**RYZ RGB v4.0** is a standalone, zero-telemetry desktop lighting and cooler LCD control suite rewritten in **pure native Rust** with **GPUI (DirectX 11)** GPU rendering.

It talks directly to your **MSI B550M** USB HID controller, **NVIDIA GPU** NVAPI I2C bus, and **Thermalright USB LCD** cooler display with no webview, no Node.js runtime, no background vendor bloat, and instant native performance.

---

## Download & Install

Grab the latest release from [GitHub Releases](https://github.com/riyazalsodie/RYZ-RGB/releases/latest):

| File | Type | Notes |
| :--- | :--- | :--- |
| **`RYZRGB_Setup_v4.0.0.exe`** | Inno Setup Installer (x64) | Recommended. Installs per-user by default (optional all-users dialog), creates Start Menu & optional Desktop shortcuts, optional Windows auto-startup (`-minimized`), and clean uninstallation. |
| **`RYZRGB_v4.0.0_Portable.exe`** | Portable Single Binary (x64) | No installation required. Run anywhere; stores `ryzrgb_config.ini`, `cooler_themes.json`, and `cooler_media/` beside the executable. |

---

## What's New in v4.0 / Core Features

### 1. Native Rust + GPUI DirectX 11 UI
- GPU-accelerated **100+ FPS** interface powered by `gpui 0.3.0` and DirectX 11 with zero webview overhead.
- **Pitch-Black OLED (`#000000`) & Neon Green (`#00e65c`)** design system with embedded monochrome vector SVG sidebar icons.
- **Hardware-rounded borderless window** — DWM rounded corners on Windows 11 and DPI-aware `CreateRoundRectRgn` / `SetWindowRgn` clipping on Windows 10 (automatically cleared when maximized), plus edge/corner resize strips.
- Bundled typography: **Nasalization** for branding and **JetBrains Mono** for controls and live telemetry.

### 2. Lighting Studio (Effect Mode & Color Mode)
- **34 built-in effects (`0..=33`)**, including Flow RGB, Cyberpunk (`#6`), Rainbow, Breathing, Dual Tone, Fire, Plasma, and Solid Color.
- Clean **Effect Mode / Color Mode** switcher that automatically keeps your active effect and palette in sync.
- Open Color Mode picker with **72-segment GPU Hue spectrum slider**, Saturation, R/G/B sliders, and **16 quick swatches**.
- **360° directional compass**, Forward/Reverse flow switch, Speed, Wave Density, and LEDs-per-fan controls.
- **Sync All** or independent zone control across `JRAINBOW1`, `JRAINBOW2`, `12V JRGB`, and `GPU`.
- Non-linear perceptual low-brightness floor and `0% ↔ 1%` hardware wake transition fix, plus throttled 12V JRGB color updates.

### 3. NVIDIA GPU RGB Control (NVAPI I2C)
- Direct **NVAPI I2C** streaming (`Port 1 @ 0x68`) with DXGI adapter detection.
- Independent GPU brightness slider and one-click hardware wake / re-sync.

### 4. Thermalright USB LCD Cooler Studio (TRCC-Style)
- Direct **WinUSB** communication (`0x87AD:0x70DB`) via `nusb` with no TRCC background service needed.
- **2-pane Studio layout**: **Theme Editor** / **Local Themes** on the left and an interactive **320×320 drag-and-drop LCD preview** on the right with magnetic center snap guides and empty-space photo drag-panning.
- Customizable overlay widgets: `CPU°`, `GPU°`, `CPU%`, `GPU%`, `RAM%`, `Clock`, `Date`, and `Custom Text` in **`text`**, **`pill`**, **`bar`**, or **`gauge`** styles with nudge, center, size, color, and label controls.
- **Smooth decoupled media playback** for animated GIF, WebP, PNG, and JPEG backgrounds:
  - Pre-decoded frame cache (up to 300 frames with uniform fractional timing preservation and O(log N) frame lookup).
  - Precomputed X lookup table with fused integer dimming and fast O(1)-per-pixel separable box blur.
  - Dedicated `Condvar`-driven USB sender thread with latest-frame drop semantics (`33ms` animated / `350ms` static pacing) and dynamic JPEG quality ladder (`78 → 40`).
- Persistent saved themes stored in `cooler_themes.json` and one-click **TRCC process takeover**.

### 5. Presets, Live Chassis Preview & System Tray
- Persistent INI configuration & custom lighting profiles in `ryzrgb_config.ini`.
- Real-time GPU-rendered chassis preview.
- Windows auto-startup support (`-minimized` / `/tray`) and conflicting process detection (MSI Center, Mystic Light, SignalRGB, OpenRGB, iCUE, TRCC).
- Always-on **foreground system tray event loop** ensuring reliable restore on left-click, double-click, or **Open RYZ RGB**, plus **Toggle Master Lights**, **Re-sync Hardware**, and **Exit RYZ RGB** while hidden or minimized.

---

## Hardware Compatibility & Wire Protocols

| Device / Subsystem | Interface / IDs | Protocol Details |
| :--- | :--- | :--- |
| **MSI B550M PRO-VDH** (and compatible MSI RGB controllers) | USB HID (`VID: 0x1462`, `PID: 0x7C95`) | Report `0x52` (185B init & 12V JRGB mode sync) + Report `0x53` (725B per-LED ARGB stream for `JRAINBOW1` & `JRAINBOW2`). |
| **NVIDIA GPU RGB** | NVAPI I2C (`Port 1`, `0x68 << 1`) + DXGI | Direct 64-byte `NV_I2C_INFO_V3` register streaming with independent brightness. |
| **Thermalright USB LCD** | WinUSB (`VID: 0x87AD`, `PID: 0x70DB`) | Direct USB LCD frame streaming via `nusb` with JPEG quality ladder and RGB rotation/resize/brightness pipeline. |

---

## Repository Structure

```text
RYZRGB/
├── assets/                    # App icon (.ico/.rc), logo.png, bundled fonts (.ttf)
├── installer/
│   ├── ryzrgb.iss             # Inno Setup 6 installer script (v4.0.0)
│   ├── installer.rc           # Legacy v3.0 C++ installer resource script
│   ├── main_installer.cpp     # Legacy v3.0 C++ installer source
│   └── resource.h             # Legacy v3.0 C++ installer resource IDs
├── native-core/               # Legacy v3.0 C++20 / DirectX 11 / ImGui reference
├── src/
│   ├── main.rs                # GPUI entrypoint, window frame rounding & tray event loop
│   ├── engine.rs              # Decoupled HID, GPU, cooler render & USB sender workers
│   ├── cooler_render.rs       # Frame cache, O(1) blur, media blit & overlay renderer
│   ├── state.rs               # INI persistence (ryzrgb_config.ini) & Windows startup registry
│   ├── hw/
│   │   ├── msi_hw.rs          # MSI USB HID protocol (Reports 0x52 / 0x53)
│   │   ├── gpu_hw.rs          # NVAPI I2C & DXGI GPU detection
│   │   ├── cooler_hw.rs       # Thermalright WinUSB LCD transport & overlay models
│   │   ├── effects.rs         # 34 lighting effects & perceptual brightness curve
│   │   └── sensors.rs         # CPU/RAM/GPU telemetry & local clock
│   └── ui/
│       ├── mod.rs             # RyzApp root state, drag handlers & frame loop
│       ├── theme.rs           # Pitch-black OLED & Neon Green palette
│       ├── icons.rs           # Embedded monochrome vector SVG assets
│       ├── sidebar.rs         # Navigation sidebar & live status telemetry
│       ├── titlebar.rs        # Custom borderless titlebar & window controls
│       ├── widgets.rs         # Custom GPU sliders, toggles, pills & color pickers
│       ├── lighting_tab.rs    # Effect/Color Mode studio & 360° compass
│       ├── cooler_tab.rs      # TRCC-style 2-pane LCD editor & drag-and-drop preview
│       ├── presets_tab.rs     # Saved profile management
│       ├── preview_tab.rs     # Live chassis preview
│       └── settings_tab.rs    # Tray, startup, conflict & hardware diagnostics
├── build.rs                   # Embeds Windows icon resource via embed-resource
├── Cargo.toml                 # Rust Edition 2024 package & release profile
├── ryzrgb_config.ini          # Example persistent configuration
└── README.md
```

---

## Building From Source

### Prerequisites
- **Windows 10 / 11 (x64)**
- **Rust toolchain** (MSVC target, Edition 2024 support)
- **Visual Studio Build Tools** (C++ desktop tools & Windows SDK)
- **Inno Setup 6** (optional, only to compile the installer)

### 1. Run Unit Tests & Build Release Binary

```powershell
cargo test --release
cargo build --release
```

The standalone executable is written to `target\release\ryzrgb.exe`.

### 2. Compile the Inno Setup Installer

```powershell
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" "installer\ryzrgb.iss"
```

The installer is output to `dist\RYZRGB_Setup_v4.0.0.exe`.

---

## Configuration (`ryzrgb_config.ini`)

RYZ RGB automatically creates and updates `ryzrgb_config.ini` (alongside `cooler_themes.json` and `cooler_media/` for the LCD Cooler Studio) in the same directory as the executable:

```ini
[General]
masterPower=1
syncAll=1
gpuIndependentBrightness=1
streamRateFps=60
minimizeToTray=1
closeToTray=1
autoStartup=1
startMinimized=0
autoHealUsb=1

[MasterZone]
effect=1
brightness=85
speed=1.4
waveWidth=1
direction=0
angleDegrees=45
ledsPerFan=12
paletteCount=2
color0=0.06,0.72,0.35,1
color1=0,0,0,1
```

---

## License

Distributed under the **MIT License**.
