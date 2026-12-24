import { invoke } from '@tauri-apps/api/core'
import type {
  AppSettings,
  AppState,
  CustomProfile,
  FullStatePayload,
  PreviewFrame,
  TelemetryStatus,
  ZoneConfig,
  ZoneKey,
} from '@/types/ryzrgb'

export function isTauriEnv(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T | null> {
  if (!isTauriEnv()) return null
  try {
    return await invoke<T>(cmd, args)
  } catch (err) {
    console.error(`[RYZ RGB IPC] ${cmd} failed:`, err)
    return null
  }
}

export const ryzApi = {
  getFullState: () => call<FullStatePayload>('get_full_state'),
  getTelemetry: () => call<TelemetryStatus>('get_telemetry'),
  getPreviewFrame: () => call<PreviewFrame>('get_preview_frame'),
  setMasterPower: (enabled: boolean) => call<void>('set_master_power', { enabled }),
  setSyncAll: (enabled: boolean) => call<void>('set_sync_all', { enabled }),
  setGpuIndependentBrightness: (enabled: boolean) =>
    call<void>('set_gpu_independent_brightness', { enabled }),
  setGpuBrightness: (brightness: number) => call<void>('set_gpu_brightness', { brightness }),
  updateZone: (zone: ZoneKey, config: ZoneConfig) => call<void>('update_zone', { zone, config }),
  saveProfile: (name: string) => call<CustomProfile[]>('save_profile', { name }),
  applyProfile: (index: number) => call<AppState | null>('apply_profile', { index }),
  deleteProfile: (index: number) => call<CustomProfile[]>('delete_profile', { index }),
  updateSettings: (settings: AppSettings) => call<AppSettings>('update_settings', { settings }),
  saveConfig: () => call<boolean>('save_config'),
  reloadConfig: () => call<AppState | null>('reload_config'),
  resyncMbHardware: () => call<boolean>('resync_mb_hardware'),
  wakeGpuHardware: () => call<boolean>('wake_gpu_hardware'),
  resyncAllHardware: () => call<[boolean, boolean]>('resync_all_hardware'),
  stopConflictingProcesses: () => call<number>('stop_conflicting_processes'),
  windowMinimize: () => call<void>('window_minimize'),
  windowToggleMaximize: () => call<boolean>('window_toggle_maximize'),
  windowClose: () => call<void>('window_close'),
}
