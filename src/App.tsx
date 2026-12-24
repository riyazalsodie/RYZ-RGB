import { useCallback, useEffect, useRef, useState } from 'react'
import { AlertTriangle, CheckCircle2, Info } from 'lucide-react'
import { Sidebar } from '@/components/Sidebar'
import { Titlebar } from '@/components/Titlebar'
import { ChassisPreviewTab } from '@/components/tabs/ChassisPreviewTab'
import { LightingStudioTab } from '@/components/tabs/LightingStudioTab'
import { PresetsTab } from '@/components/tabs/PresetsTab'
import { SettingsTab } from '@/components/tabs/SettingsTab'
import { TelemetryTab } from '@/components/tabs/TelemetryTab'
import { Button } from '@/components/ui/button'
import { ScrollArea } from '@/components/ui/scroll-area'
import { TooltipProvider } from '@/components/ui/tooltip'
import { isTauriEnv, ryzApi } from '@/lib/tauri'
import {
  defaultAppState,
  defaultTelemetry,
  type AppSettings,
  type AppState,
  type NavTab,
  type TelemetryStatus,
  type ZoneConfig,
  type ZoneKey,
} from '@/types/ryzrgb'

export default function App() {
  const [activeTab, setActiveTab] = useState<NavTab>('studio')
  const [appState, setAppState] = useState<AppState>(() => defaultAppState())
  const [telemetry, setTelemetry] = useState<TelemetryStatus>(() => defaultTelemetry())
  const [configPath, setConfigPath] = useState<string>('ryzrgb_config.ini')
  const [banner, setBanner] = useState<string | null>(null)
  const bannerTimerRef = useRef<number | null>(null)

  const showBanner = useCallback((msg: string) => {
    setBanner(msg)
    if (bannerTimerRef.current !== null) {
      window.clearTimeout(bannerTimerRef.current)
    }
    bannerTimerRef.current = window.setTimeout(() => {
      setBanner(null)
    }, 3800)
  }, [])

  // Initial full state hydration
  useEffect(() => {
    let mounted = true
    const init = async () => {
      const payload = await ryzApi.getFullState()
      if (mounted && payload) {
        setAppState(payload.state)
        setTelemetry(payload.telemetry)
        setConfigPath(payload.configPath)
      }
    }
    void init()
    return () => {
      mounted = false
      if (bannerTimerRef.current !== null) window.clearTimeout(bannerTimerRef.current)
    }
  }, [])

  // 1 Hz live telemetry polling
  useEffect(() => {
    let mounted = true
    const id = window.setInterval(async () => {
      const next = await ryzApi.getTelemetry()
      if (mounted && next) {
        setTelemetry(next)
        setAppState((prev) =>
          prev.masterPower !== next.masterPower ? { ...prev, masterPower: next.masterPower } : prev,
        )
      }
    }, 1000)
    return () => {
      mounted = false
      window.clearInterval(id)
    }
  }, [])

  const handleTogglePower = () => {
    const next = !appState.masterPower
    setAppState((prev) => ({ ...prev, masterPower: next }))
    void ryzApi.setMasterPower(next)
    showBanner(next ? 'Master lighting power enabled.' : 'Master lighting muted (blackout).')
  }

  const handleToggleSyncAll = (syncAll: boolean) => {
    setAppState((prev) => {
      if (prev.syncAll && !syncAll) {
        return {
          ...prev,
          syncAll: false,
          zone1: structuredClone(prev.masterZone),
          zone2: structuredClone(prev.masterZone),
        }
      }
      return { ...prev, syncAll }
    })
    void ryzApi.setSyncAll(syncAll)
  }

  const handleUpdateZone = (zone: ZoneKey, config: ZoneConfig) => {
    setAppState((prev) => {
      if (zone === 'master') return { ...prev, masterZone: config }
      if (zone === 'zone1') return { ...prev, zone1: config }
      if (zone === 'zone2') return { ...prev, zone2: config }
      return { ...prev, gpuZone: config }
    })
    void ryzApi.updateZone(zone, config)
  }

  const handleToggleGpuIndependent = (enabled: boolean) => {
    setAppState((prev) => ({ ...prev, gpuIndependentBrightness: enabled }))
    void ryzApi.setGpuIndependentBrightness(enabled)
  }

  const handleChangeGpuBrightness = (brightness: number) => {
    setAppState((prev) => ({
      ...prev,
      gpuZone: { ...prev.gpuZone, brightness },
    }))
    void ryzApi.setGpuBrightness(brightness)
  }

  const handleSaveProfile = async (name: string) => {
    const profiles = await ryzApi.saveProfile(name)
    if (profiles) {
      setAppState((prev) => ({ ...prev, profiles }))
      showBanner(`Profile "${name}" saved and persisted to ryzrgb_config.ini.`)
    }
  }

  const handleApplyProfile = async (index: number) => {
    const name = appState.profiles[index]?.name ?? 'Profile'
    const updated = await ryzApi.applyProfile(index)
    if (updated) {
      setAppState(updated)
      showBanner(`Profile "${name}" applied.`)
    }
  }

  const handleDeleteProfile = async (index: number) => {
    const name = appState.profiles[index]?.name ?? 'Profile'
    const profiles = await ryzApi.deleteProfile(index)
    if (profiles) {
      setAppState((prev) => ({ ...prev, profiles }))
      showBanner(`Profile "${name}" deleted.`)
    }
  }

  const handleUpdateSettings = async (settings: AppSettings) => {
    setAppState((prev) => ({ ...prev, settings }))
    const saved = await ryzApi.updateSettings(settings)
    if (saved) {
      setAppState((prev) => ({ ...prev, settings: saved }))
    }
  }

  const handleSaveConfig = async () => {
    const ok = await ryzApi.saveConfig()
    showBanner(ok ? 'Configuration saved to ryzrgb_config.ini.' : 'Failed to save configuration.')
  }

  const handleReloadConfig = async () => {
    const updated = await ryzApi.reloadConfig()
    if (updated) {
      setAppState(updated)
      showBanner('Configuration reloaded from ryzrgb_config.ini.')
    } else {
      showBanner('Could not reload ryzrgb_config.ini.')
    }
  }

  const handleResyncMb = async () => {
    const ok = await ryzApi.resyncMbHardware()
    showBanner(
      ok
        ? 'Motherboard HID controller re-synchronized.'
        : 'Motherboard HID controller not found (VID:1462 PID:7C95).',
    )
  }

  const handleWakeGpu = async () => {
    const ok = await ryzApi.wakeGpuHardware()
    showBanner(
      ok
        ? 'Dispatched Hardware Wake Sequence to GPU RGB MCU!'
        : 'NVAPI GPU RGB controller unavailable or unsupported.',
    )
  }

  const handleStopConflicts = async () => {
    const stopped = await ryzApi.stopConflictingProcesses()
    const next = await ryzApi.getTelemetry()
    if (next) setTelemetry(next)
    if (stopped !== null && stopped > 0) {
      showBanner(`Stopped ${stopped} conflicting RGB process(es) and re-synced hardware.`)
    } else {
      showBanner('No conflicting RGB processes could be terminated.')
    }
  }

  return (
    <TooltipProvider>
      <div className="h-screen w-screen flex flex-col overflow-hidden bg-black text-foreground border border-emerald-500/35">
        <Titlebar telemetry={telemetry} />

        <div className="flex flex-1 min-h-0 overflow-hidden">
          <Sidebar
            activeTab={activeTab}
            onTabChange={setActiveTab}
            masterPower={appState.masterPower}
            onTogglePower={handleTogglePower}
            onSaveConfig={() => void handleSaveConfig()}
            telemetry={telemetry}
          />

          <main className="flex-1 min-w-0 min-h-0 bg-[#010302]">
            <ScrollArea className="h-full w-full">
              <div className="p-4 flex flex-col gap-3 max-w-[1100px]">
                {!isTauriEnv() && (
                  <div className="flex items-center gap-2 rounded-md border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-[11px] text-amber-200">
                    <Info className="size-3.5 shrink-0" />
                    Running in browser preview mode — hardware controls require the desktop app.
                  </div>
                )}

                {telemetry.conflictingProcesses.length > 0 && (
                  <div className="flex items-center justify-between gap-3 flex-wrap rounded-md border border-amber-500/50 bg-amber-500/12 px-3 py-2 text-xs text-amber-200">
                    <div className="flex items-center gap-2 min-w-0">
                      <AlertTriangle className="size-4 shrink-0 text-amber-400" />
                      <span className="truncate">
                        Conflicting RGB app(s) detected (causes flickering):{' '}
                        <strong className="font-semibold text-amber-100">
                          {Array.from(
                            new Set(telemetry.conflictingProcesses.map((p) => p.name)),
                          ).join(', ')}
                        </strong>{' '}
                        ({telemetry.conflictingProcesses.length})
                      </span>
                    </div>
                    <Button
                      size="xs"
                      variant="outline"
                      className="border-amber-400/50 bg-amber-500/15 text-amber-100 hover:bg-amber-500/30 hover:text-white"
                      onClick={() => void handleStopConflicts()}
                    >
                      Stop Conflicting Apps & Re-sync
                    </Button>
                  </div>
                )}

                {banner && (
                  <div className="flex items-center gap-2 rounded-md border border-emerald-500/45 bg-emerald-500/15 px-3 py-2 text-xs text-emerald-200 shadow-sm">
                    <CheckCircle2 className="size-3.5 shrink-0 text-emerald-400" />
                    {banner}
                  </div>
                )}

                {activeTab === 'studio' && (
                  <LightingStudioTab
                    appState={appState}
                    telemetry={telemetry}
                    onToggleSyncAll={handleToggleSyncAll}
                    onUpdateZone={handleUpdateZone}
                    onToggleGpuIndependent={handleToggleGpuIndependent}
                    onChangeGpuBrightness={handleChangeGpuBrightness}
                    onWakeGpu={() => void handleWakeGpu()}
                  />
                )}

                {activeTab === 'chassis' && <ChassisPreviewTab telemetry={telemetry} />}

                {activeTab === 'presets' && (
                  <PresetsTab
                    profiles={appState.profiles}
                    onSaveProfile={(name) => void handleSaveProfile(name)}
                    onApplyProfile={(idx) => void handleApplyProfile(idx)}
                    onDeleteProfile={(idx) => void handleDeleteProfile(idx)}
                  />
                )}

                {activeTab === 'settings' && (
                  <SettingsTab
                    settings={appState.settings}
                    configPath={configPath}
                    onUpdateSettings={(next) => void handleUpdateSettings(next)}
                    onSaveConfig={() => void handleSaveConfig()}
                    onReloadConfig={() => void handleReloadConfig()}
                    onResyncMb={() => void handleResyncMb()}
                  />
                )}

                {activeTab === 'telemetry' && (
                  <TelemetryTab
                    telemetry={telemetry}
                    onResyncMb={() => void handleResyncMb()}
                    onWakeGpu={() => void handleWakeGpu()}
                  />
                )}
              </div>
            </ScrollArea>
          </main>
        </div>
      </div>
    </TooltipProvider>
  )
}
