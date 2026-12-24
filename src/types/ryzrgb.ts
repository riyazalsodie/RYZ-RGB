export interface ColorRgba {
  r: number
  g: number
  b: number
  a: number
}

export interface MultiColorPalette {
  count: number
  colors: ColorRgba[]
}

export interface ZoneConfig {
  palette: MultiColorPalette
  effect: number
  brightness: number
  speed: number
  waveWidth: number
  direction: number
  angleDegrees: number
  ledsPerFan: number
}

export interface CustomProfile {
  name: string
  zone: ZoneConfig
}

export interface AppSettings {
  minimizeToTray: boolean
  closeToTray: boolean
  autoStartup: boolean
  startMinimized: boolean
  streamRateFps: number
  autoHealUsb: boolean
}

export interface AppState {
  masterPower: boolean
  syncAll: boolean
  gpuIndependentBrightness: boolean
  masterZone: ZoneConfig
  zone1: ZoneConfig
  zone2: ZoneConfig
  gpuZone: ZoneConfig
  settings: AppSettings
  profiles: CustomProfile[]
}

export interface GpuTelemetryInfo {
  name: string
  shortName: string
  vendor: string
  subvendor: string
  vendorId: number
  deviceId: number
  subSysId: number
  dedicatedVramMb: number
  isMsi: boolean
  isValid: boolean
}

export interface ConflictingProcess {
  pid: number
  name: string
}

export interface TelemetryStatus {
  mbConnected: boolean
  mbInSync: boolean
  mbPackets: number
  mbErrors: number
  gpuConnected: boolean
  gpuPackets: number
  gpuErrors: number
  gpuInfo: GpuTelemetryInfo
  masterPower: boolean
  syncAll: boolean
  gpuIndependentBrightness: boolean
  activeMbBrightness: number
  activeGpuBrightness: number
  streamRateFps: number
  liveFps: number
  ramMb: number
  configPath: string
  conflictingProcesses: ConflictingProcess[]
}

export interface PreviewFrame {
  fan1: [number, number, number][]
  fan2: [number, number, number][]
  strip: [number, number, number][]
  gpuRgb: [number, number, number]
  angleDegrees: number
  direction: number
  activeGpuBrightness: number
  gpuIndependentBrightness: boolean
  masterPower: boolean
}

export interface FullStatePayload {
  state: AppState
  telemetry: TelemetryStatus
  configPath: string
}

export type ZoneKey = 'master' | 'zone1' | 'zone2' | 'gpu'
export type NavTab = 'studio' | 'chassis' | 'presets' | 'settings' | 'telemetry'

export const EFFECTS: { id: number; name: string }[] = [
  { id: 0, name: '01. SignalRGB Rainbow Wave (Fluid Spectrum Flow)' },
  { id: 1, name: '02. Flow RGB (Custom Multi-Color Palette Flow)' },
  { id: 2, name: '03. Static Solid Color' },
  { id: 3, name: '04. Color Shift Cycle' },
  { id: 4, name: '05. Breathing Pulse (Single)' },
  { id: 5, name: '06. Dual Tone Complementary' },
  { id: 6, name: '07. Cyberpunk Neon (Cyan/Magenta)' },
  { id: 7, name: '08. Matrix Digital Rain (Terminal)' },
  { id: 8, name: '09. Ocean Tide (Deep Blue/Aqua)' },
  { id: 9, name: '10. Sunset Horizon (Amber/Rose)' },
  { id: 10, name: '11. Northern Lights (Emerald Aurora)' },
  { id: 11, name: '12. Fire & Lava (Ember Flicker)' },
  { id: 12, name: '13. Toxic Acid (Lime/Yellow)' },
  { id: 13, name: '14. Vaporwave Sunset (Synthwave)' },
  { id: 14, name: '15. Solar Flare (Golden Crimson)' },
  { id: 15, name: '16. Police Pursuit (Red/Blue Strobe)' },
  { id: 16, name: '17. Meteor Shower (Speed Cascade)' },
  { id: 17, name: '18. Starry Night (Shimmer Twinkle)' },
  { id: 18, name: '19. Strobe Storm (High Energy)' },
  { id: 19, name: '20. Ice Blizzard (Frost White/Cyan)' },
  { id: 20, name: '21. Marquee Running Chase' },
  { id: 21, name: '22. Pulse Wave (Heartbeat Double)' },
  { id: 22, name: '23. Candy Cane (Red/Ice White)' },
  { id: 23, name: '24. Emerald Forest (Deep Pine)' },
  { id: 24, name: '25. Amethyst Crystal (Royal Violet)' },
  { id: 25, name: '26. Gold Ingot (Metallic Bronze)' },
  { id: 26, name: '27. Blood Moon (Eerie Crimson)' },
  { id: 27, name: '28. Heatmap Thermal (Cold to Hot)' },
  { id: 28, name: '29. Lava Lamp (Viscous Bleed)' },
  { id: 29, name: '30. Disco Party (Multi-Color Flash)' },
  { id: 30, name: '31. Screen Ambient Mirror (Live Desktop Edge Sync)' },
  { id: 31, name: '32. Audio Reactive Pulse (Beat Rhythm Dynamic)' },
  { id: 32, name: '33. Thermal Hardware Guard (Green-to-Red Alert)' },
  { id: 33, name: '34. Blackout / Turn Completely OFF' },
]

export function colorToHex(c: ColorRgba): string {
  const toByte = (v: number) =>
    Math.max(0, Math.min(255, Math.round(v * 255)))
      .toString(16)
      .padStart(2, '0')
  return `#${toByte(c.r)}${toByte(c.g)}${toByte(c.b)}`
}

export function hexToColor(hex: string): ColorRgba {
  const clean = hex.replace('#', '')
  const r = parseInt(clean.slice(0, 2), 16) / 255
  const g = parseInt(clean.slice(2, 4), 16) / 255
  const b = parseInt(clean.slice(4, 6), 16) / 255
  return {
    r: Number.isFinite(r) ? r : 0,
    g: Number.isFinite(g) ? g : 0,
    b: Number.isFinite(b) ? b : 0,
    a: 1,
  }
}

export function rgbTupleToCss([r, g, b]: [number, number, number], alpha = 1): string {
  return alpha >= 1 ? `rgb(${r}, ${g}, ${b})` : `rgba(${r}, ${g}, ${b}, ${alpha})`
}

export function defaultZone(): ZoneConfig {
  return {
    effect: 0,
    brightness: 60,
    speed: 1.0,
    waveWidth: 1.0,
    direction: 0,
    angleDegrees: 0,
    ledsPerFan: 12,
    palette: {
      count: 4,
      colors: [
        { r: 0.0, g: 0.92, b: 1.0, a: 1.0 },
        { r: 0.85, g: 0.15, b: 1.0, a: 1.0 },
        { r: 1.0, g: 0.75, b: 0.0, a: 1.0 },
        { r: 0.0, g: 1.0, b: 0.45, a: 1.0 },
        { r: 1.0, g: 0.2, b: 0.2, a: 1.0 },
        { r: 0.2, g: 0.45, b: 1.0, a: 1.0 },
      ],
    },
  }
}

export function defaultAppState(): AppState {
  return {
    masterPower: true,
    syncAll: true,
    gpuIndependentBrightness: true,
    masterZone: defaultZone(),
    zone1: defaultZone(),
    zone2: defaultZone(),
    gpuZone: { ...defaultZone(), brightness: 70 },
    settings: {
      minimizeToTray: true,
      closeToTray: true,
      autoStartup: false,
      startMinimized: false,
      streamRateFps: 33,
      autoHealUsb: true,
    },
    profiles: [],
  }
}

export function defaultTelemetry(): TelemetryStatus {
  return {
    mbConnected: false,
    mbInSync: false,
    mbPackets: 0,
    mbErrors: 0,
    gpuConnected: false,
    gpuPackets: 0,
    gpuErrors: 0,
    gpuInfo: {
      name: 'Detecting Graphics Adapter...',
      shortName: 'GPU',
      vendor: 'NVIDIA',
      subvendor: 'Standard / OEM',
      vendorId: 0,
      deviceId: 0,
      subSysId: 0,
      dedicatedVramMb: 0,
      isMsi: false,
      isValid: false,
    },
    masterPower: true,
    syncAll: true,
    gpuIndependentBrightness: true,
    activeMbBrightness: 60,
    activeGpuBrightness: 70,
    streamRateFps: 33,
    liveFps: 0,
    ramMb: 0,
    configPath: 'ryzrgb_config.ini',
    conflictingProcesses: [],
  }
}
