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
export type NavTab = 'lighting' | 'presets' | 'preview' | 'settings'

export const EFFECTS: { id: number; name: string }[] = [
  { id: 0, name: 'Rainbow Wave' },
  { id: 1, name: 'Color Flow' },
  { id: 2, name: 'Solid Color' },
  { id: 3, name: 'Color Cycle' },
  { id: 4, name: 'Breathing' },
  { id: 5, name: 'Dual Tone' },
  { id: 6, name: 'Cyberpunk' },
  { id: 7, name: 'Matrix Rain' },
  { id: 8, name: 'Ocean' },
  { id: 9, name: 'Sunset' },
  { id: 10, name: 'Aurora' },
  { id: 11, name: 'Fire' },
  { id: 12, name: 'Toxic Acid' },
  { id: 13, name: 'Vaporwave' },
  { id: 14, name: 'Solar Flare' },
  { id: 15, name: 'Police' },
  { id: 16, name: 'Meteor' },
  { id: 17, name: 'Starry Night' },
  { id: 18, name: 'Strobe' },
  { id: 19, name: 'Ice Blizzard' },
  { id: 20, name: 'Chase' },
  { id: 21, name: 'Heartbeat' },
  { id: 22, name: 'Candy Cane' },
  { id: 23, name: 'Emerald Forest' },
  { id: 24, name: 'Amethyst' },
  { id: 25, name: 'Gold' },
  { id: 26, name: 'Blood Moon' },
  { id: 27, name: 'Heatmap' },
  { id: 28, name: 'Lava Lamp' },
  { id: 29, name: 'Disco' },
  { id: 30, name: 'Screen Mirror' },
  { id: 31, name: 'Audio Pulse' },
  { id: 32, name: 'Temp Alert' },
  { id: 33, name: 'Lights Off' },
]

export interface FeaturedEffect {
  id: number
  label: string
  gradient: string
  dynamic?: 'flow' | 'solid'
}

export const FEATURED_EFFECTS: FeaturedEffect[] = [
  {
    id: 0,
    label: 'Rainbow',
    gradient: 'linear-gradient(90deg, #ff3b3b, #ffae00, #3dff6e, #00e5ff, #8b5cf6, #ff3bc2)',
  },
  {
    id: 1,
    label: 'Color Flow',
    gradient: 'linear-gradient(90deg, #10b981, #06b6d4)',
    dynamic: 'flow',
  },
  {
    id: 2,
    label: 'Solid',
    gradient: '#10b981',
    dynamic: 'solid',
  },
  {
    id: 4,
    label: 'Breathing',
    gradient: 'linear-gradient(90deg, #052e1e, #10b981, #6ee7b7, #10b981, #052e1e)',
    dynamic: 'solid',
  },
  {
    id: 6,
    label: 'Cyberpunk',
    gradient: 'linear-gradient(90deg, #00f0ff, #d946ef, #ff2a85)',
  },
  {
    id: 10,
    label: 'Aurora',
    gradient: 'linear-gradient(90deg, #00ff7f, #00d2d3, #6366f1)',
  },
  {
    id: 11,
    label: 'Fire',
    gradient: 'linear-gradient(90deg, #7f1d1d, #ef4444, #f97316, #facc15)',
  },
  {
    id: 8,
    label: 'Ocean',
    gradient: 'linear-gradient(90deg, #1e3a8a, #0284c7, #22d3ee)',
  },
]

export interface QuickPalette {
  name: string
  hexes: string[]
}

export const QUICK_PALETTES: QuickPalette[] = [
  { name: 'Neon Green', hexes: ['#00ff66', '#00d9ff', '#052e1a'] },
  { name: 'Cyberpunk', hexes: ['#00f0ff', '#e81cff', '#ff2a55'] },
  { name: 'Ocean Ice', hexes: ['#0066ff', '#00e5ff', '#a5f3fc'] },
  { name: 'Sunset', hexes: ['#ff5e00', '#ff2a70', '#ffbe0b'] },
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

export function zoneGradient(zone: ZoneConfig): string {
  const count = Math.max(2, Math.min(6, zone.palette.count))
  const cols = zone.palette.colors.slice(0, count).map(colorToHex)
  if (zone.effect === 0) {
    return 'linear-gradient(90deg, #ff3b3b, #ffae00, #3dff6e, #00e5ff, #8b5cf6, #ff3bc2)'
  }
  if (zone.effect === 2) {
    return cols[0] ?? '#10b981'
  }
  if (cols.length < 2) return cols[0] ?? '#10b981'
  return `linear-gradient(90deg, ${cols.join(', ')})`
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
