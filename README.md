# ⚡ RYZRGB Studio Pro

<p align="center">
  <img src="assets/nasalization.ttf" alt="RYZRGB" width="0" height="0" />
  <strong>Ultra-Lightweight, Zero-Bloat Native C++20 / DirectX 11 RGB Studio Engine</strong>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Language-C%2B%2B20-00599C?style=for-the-badge&logo=c%2B%2B" alt="C++20" />
  <img src="https://img.shields.io/badge/Graphics-DirectX%2011-0078D7?style=for-the-badge" alt="DirectX 11" />
  <img src="https://img.shields.io/badge/RAM%20Footprint-%3C%2045%20MB-10B981?style=for-the-badge" alt="RAM < 45 MB" />
  <img src="https://img.shields.io/badge/CPU%20Usage-%3C%200.4%25-10B981?style=for-the-badge" alt="CPU < 0.4%" />
  <img src="https://img.shields.io/badge/Target-MSI%20B550M%20PRO--VDH-ED1C24?style=for-the-badge" alt="MSI B550M" />
  <img src="https://img.shields.io/badge/License-MIT-blue?style=for-the-badge" alt="License" />
</p>

---

## 🚀 Overview

**RYZRGB** is a standalone, high-performance addressable RGB control suite engineered in native **C++20** and rendered with **DirectX 11** and **Dear ImGui**. 

Built as a direct rejection of heavyweight Electron/Node.js-based lighting utilities, RYZRGB connects directly to the motherboard's USB HID microcontroller to deliver 60+ FPS fluid spatial lighting waves, 360-degree direction dials, audio reactive spectrums, and screen ambient mirroring—while consuming **under 45 MB of RAM** and virtually **0% CPU**.

---

## ⚡ Architectural Comparison: RYZRGB vs. Industry Suites

| Metric / Dimension | ⚡ **RYZRGB Studio Pro** | 🔴 **SignalRGB** | 🟡 **Corsair iCUE** | 🐉 **MSI Center / Mystic** |
| :--- | :--- | :--- | :--- | :--- |
| **Core Architecture** | **Native C++20 / Win32 / DX11** | Chromium / Electron / Node.js | Qt / C++ / Background Daemons | .NET / WCF Services / UWP |
| **RAM Footprint** | **~42 MB** | 380 MB – 650 MB | 450 MB – 900 MB | 280 MB – 500 MB |
| **Idle CPU Overhead** | **< 0.4%** | 3.5% – 9.0% | 2.5% – 6.0% | 1.8% – 4.5% |
| **Cold Boot Latency** | **< 120 ms (Instant)** | 7,000 ms – 14,000 ms | 6,000 ms – 11,000 ms | 10,000 ms – 20,000 ms |
| **Hardware IO Path** | **Direct Kernel Win32 HID Handle** | `node-hid` / WinUSB abstraction | Virtual Bus Driver Stack | Multi-service WCF IPC pipeline |
| **Executable Size** | **~1.09 MB (Single Binary)** | ~180 MB installer (> 400 MB disk) | ~1.1 GB installer (> 2.5 GB disk) | ~600 MB suite |
| **Telemetry & Privacy** | **Zero Tracking / Zero Telemetry** | Mandatory Account & Analytics | Cloud Analytics & Telemetry | Device Telemetry & Update Services |
| **Window Frame** | **DWM Borderless (Hardware Rounded)** | Custom Webview Frame | Qt Borderless Frame | Standard Windows Frame |

---

## 🛠️ Core Systems & Features

### 1. 360-Degree Draggable Directional Compass
- Real-time angular propagation vector solver ($0^\circ - 360^\circ$).
- Cardinal and ordinal heading snap points (East, Southeast, South, Southwest, West, Northwest, North, Northeast).
- Bidirectional wave inversion switch (**Forward >>>** / **<<< Reverse**).

### 2. Fluid Monotonic Traveling Wave Pipeline
- Eliminates symmetric standing-wave bouncing by implementing monotonic angular phase offsets:
  $$\text{Phase}(i) = \frac{\text{LED}_i}{\text{LEDsPerFan}} + (\text{FanIdx} \cdot \Delta) + \text{AngleHeading}$$
- Non-linear perceptual brightness gamma compensation ($V_{\text{out}} = 0.05 + 0.95 \cdot B^{1.4}$) ensuring WS2812 diode visibility across low duty cycles.

### 3. Screen Ambient Mirroring (DXGI Desktop Duplication)
- Real-time monitor edge sampling using native GPU desktop duplication (`IDXGIOutputDuplication`).
- Direct VRAM border extraction with sub-2ms latency, syncing PC chassis fans to in-game explosions and cinematics with zero CPU copying.

### 4. Audio Reactive Spectrum Visualizer (WASAPI Loopback)
- Intercepts desktop audio streams via Windows Audio Session API (`WASAPI`) loopback.
- 64-band Fast Fourier Transform (FFT) mapping bass kicks ($20\text{ Hz} - 150\text{ Hz}$) to center fan hubs and mid/treble frequencies to outer ring flow.

### 5. Hardware Thermal Reactive Guard
- Real-time CPU and GPU temperature telemetry tracking.
- Automated gradient shifting into amber/crimson thermal alert waves whenever temperatures exceed user-defined safety ceilings.

### 6. Native Win32 / DWM Hardware Rounded Borderless Frame
- Pure borderless client area stripping standard OS titlebar frames via `WM_NCCALCSIZE`.
- Hardware window boundary region clipping (`CreateRoundRectRgn`) eliminating corner artifact halos.
- Custom antialiased vector Minimize and Close titlebar controls with box-free hover states.

### 7. Dual Typography Architecture
- **Nasalization:** Reserved exclusively for the primary `"RYZRGB"` titlebar brand mark.
- **JetBrains Mono:** High-precision monospace typography powering all sliders, readouts, button labels, and system telemetry stats.

---

## 🔌 Hardware Compatibility & Technical Wire Protocol

Designed and tuned for **MSI B550M PRO-VDH** motherboards with integrated USB microcontroller:

- **USB Vendor ID (VID):** `0x1462` (Micro-Star International)
- **USB Product ID (PID):** `0x7C95` (MSI LED Controller)
- **Report `0x52` (Initialization & Mode Sync):**
  - Payload: 185 Bytes
  - Configures controller into direct dynamic software-override mode.
- **Report `0x53` (ARGB Spatial Per-LED Stream):**
  - Payload: 725 Bytes
  - Header: `0x53, 0x00, 0x01`
  - Zone 1 (JRAINBOW1): 360 Bytes ($120 \text{ LEDs} \times 3\text{B RGB}$)
  - Zone 2 (JRAINBOW2): 360 Bytes ($120 \text{ LEDs} \times 3\text{B RGB}$)
  - 12V JRGB Sync byte trailer

---

## 📂 Repository Structure

```text
RYZRGB/
├── assets/                       # Custom typography and application assets
│   ├── jetbrains_mono.ttf        # JetBrains Mono Medium (Primary UI Font)
│   ├── jetbrains_mono_bold.ttf   # JetBrains Mono Bold (Headers)
│   └── nasalization.ttf          # Nasalization (RYZRGB Title Brand Font)
├── native-core/                  # Core native C++ implementation
│   └── main_gui.cpp              # Win32, D3D11, ImGui, HID Engine, Telemetry
├── installer/                    # Modern standalone GUI setup installer
│   ├── main_installer.cpp        # C++20 / DX11 / ImGui setup wizard & shell hooks
│   ├── installer.rc              # Win32 resource script embedding application payload
│   └── resource.h                # Embedded payload resource IDs
├── third_party/                  # Vendored dependencies
│   └── imgui/                    # Dear ImGui core & Win32/DX11 backends
├── ryzrgb_config.ini             # Persistent hardware and custom effect profile storage
└── README.md                     # Technical architecture specification
```

---

## 🔨 Building From Source

### Prerequisites
- **Windows 10 / 11 64-bit**
- **Microsoft Visual Studio 2022 / 2026** (C++ Desktop Development workload)
- **Windows 10/11 SDK** (D3D11, DWM, SetupAPI, HID libraries)

### 1. Compiling the Main Engine (`RYZRGB.exe`)

Open an **x64 Native Tools Command Prompt for VS** and run:

```cmd
cl /O2 /std:c++20 /EHsc ^
   /I"third_party\imgui" ^
   native-core\main_gui.cpp ^
   third_party\imgui\imgui.cpp ^
   third_party\imgui\imgui_draw.cpp ^
   third_party\imgui\imgui_tables.cpp ^
   third_party\imgui\imgui_widgets.cpp ^
   third_party\imgui\backends\imgui_impl_win32.cpp ^
   third_party\imgui\backends\imgui_impl_dx11.cpp ^
   /Fe:RYZRGB.exe ^
   /link /SUBSYSTEM:WINDOWS ^
   user32.lib gdi32.lib dwmapi.lib shell32.lib advapi32.lib
```

### 2. Compiling the Modern Setup Installer (`RYZRGB_Setup.exe`)

To compile the self-contained single-file installer embedding the core executable, assets, and config:

```cmd
rc.exe /fo "installer\installer.res" "installer\installer.rc"

cl /O2 /std:c++20 /EHsc ^
   /I"third_party\imgui" /I"installer" ^
   installer\main_installer.cpp ^
   third_party\imgui\imgui.cpp ^
   third_party\imgui\imgui_draw.cpp ^
   third_party\imgui\imgui_tables.cpp ^
   third_party\imgui\imgui_widgets.cpp ^
   third_party\imgui\backends\imgui_impl_win32.cpp ^
   third_party\imgui\backends\imgui_impl_dx11.cpp ^
   installer\installer.res ^
   /Fe:RYZRGB_Setup.exe ^
   /link /SUBSYSTEM:WINDOWS ^
   user32.lib gdi32.lib dwmapi.lib shell32.lib advapi32.lib ole32.lib shlwapi.lib d3d11.lib
```

The resulting `RYZRGB_Setup.exe` is a 2.6 MB self-contained modern GUI wizard with zero external dependencies, automated silent mode (`/S`), custom folder selection, Desktop/Start Menu shortcuts, and Windows Add/Remove Programs integration.

---

## ⚙️ Configuration (`ryzrgb_config.ini`)

RYZRGB automatically persists all active channel states, speeds, headings, and custom preset profiles into `ryzrgb_config.ini`:

```ini
[General]
masterPower=1
syncAll=1
streamRateFps=60
minimizeToTray=1
closeToTray=1
autoStartup=0
startMinimized=0
autoHealUsb=1

[MasterZone]
effect=2
brightness=85
speed=1.400000
waveWidth=1.000000
ledsPerFan=12
direction=0
angleDegrees=45.000000
paletteCount=2
color_0=0.060000,0.720000,0.350000
color_1=0.000000,0.000000,0.000000

[Profiles]
count=3

[Profile_0]
name=Cyber Emerald
effect=2
brightness=100
speed=1.500000
waveWidth=1.200000
ledsPerFan=12
direction=0
angleDegrees=90.000000
paletteCount=2
color_0=0.060000,0.980000,0.550000
color_1=0.020000,0.040000,0.030000
```

---

## 📜 License

Distributed under the **MIT License**. Engineered for local diagnostic research, esports tournaments, and enthusiast desktop hardware introspection.
