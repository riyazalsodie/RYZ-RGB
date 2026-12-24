import { GpuBrightnessCard } from '@/components/GpuBrightnessCard'
import { ZoneControlCard } from '@/components/ZoneControlCard'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import type { AppState, TelemetryStatus, ZoneConfig, ZoneKey } from '@/types/ryzrgb'

interface LightingStudioTabProps {
  appState: AppState
  telemetry: TelemetryStatus
  onToggleSyncAll: (syncAll: boolean) => void
  onUpdateZone: (zone: ZoneKey, config: ZoneConfig) => void
  onToggleGpuIndependent: (enabled: boolean) => void
  onChangeGpuBrightness: (brightness: number) => void
  onWakeGpu: () => void
}

export function LightingStudioTab({
  appState,
  telemetry,
  onToggleSyncAll,
  onUpdateZone,
  onToggleGpuIndependent,
  onChangeGpuBrightness,
  onWakeGpu,
}: LightingStudioTabProps) {
  return (
    <div className="flex flex-col gap-4">
      {/* Sync Mode Bar */}
      <div className="flex items-center justify-between gap-3 flex-wrap rounded-lg border border-border/90 bg-card px-4 py-2.5">
        <div className="flex items-center gap-2.5 flex-wrap">
          <span className="text-[11px] font-semibold tracking-[0.1em] uppercase text-emerald-400">
            Zone Control:
          </span>
          <div className="flex items-center gap-1.5">
            <Button
              type="button"
              size="sm"
              variant={appState.syncAll ? 'default' : 'secondary'}
              onClick={() => onToggleSyncAll(true)}
            >
              SYNC ALL CHANNELS
            </Button>
            <Button
              type="button"
              size="sm"
              variant={!appState.syncAll ? 'default' : 'secondary'}
              onClick={() => onToggleSyncAll(false)}
            >
              INDEPENDENT CHANNELS
            </Button>
          </div>
        </div>

        <Badge variant="info" className="text-[10px]">
          Targets: MSI MB + {telemetry.gpuInfo.shortName}
        </Badge>
      </div>

      {appState.syncAll ? (
        <div className="flex flex-col gap-4">
          <ZoneControlCard
            title="Master Channel Lighting Engine"
            subtitle="Synchronized Motherboard & Fans (JRAINBOW1 + JRAINBOW2 + 12V JRGB)"
            zone={appState.masterZone}
            onChange={(next) => onUpdateZone('master', next)}
          />

          <GpuBrightnessCard
            independent={appState.gpuIndependentBrightness}
            gpuBrightness={appState.gpuZone.brightness}
            masterBrightness={appState.masterZone.brightness}
            telemetry={telemetry}
            onToggleIndependent={onToggleGpuIndependent}
            onChangeBrightness={onChangeGpuBrightness}
            onWakeGpu={onWakeGpu}
          />
        </div>
      ) : (
        <Tabs defaultValue="zone1" className="w-full">
          <TabsList className="w-full justify-start">
            <TabsTrigger value="zone1">JRAINBOW1 (Rear / CPU)</TabsTrigger>
            <TabsTrigger value="zone2">JRAINBOW2 (Front / Top)</TabsTrigger>
            <TabsTrigger value="gpu">MSI GPU ({telemetry.gpuInfo.shortName})</TabsTrigger>
          </TabsList>
          <TabsContent value="zone1">
            <ZoneControlCard
              title="Channel 1 (JRAINBOW1 — Rear / CPU)"
              subtitle="Header 0 • 120 LEDs Addressable Stream"
              zone={appState.zone1}
              onChange={(next) => onUpdateZone('zone1', next)}
            />
          </TabsContent>
          <TabsContent value="zone2">
            <ZoneControlCard
              title="Channel 2 (JRAINBOW2 — Front Intake / Top)"
              subtitle="Header 1 • 120 LEDs Addressable Stream"
              zone={appState.zone2}
              onChange={(next) => onUpdateZone('zone2', next)}
            />
          </TabsContent>
          <TabsContent value="gpu">
            <ZoneControlCard
              title={`Channel 3 (${telemetry.gpuInfo.shortName})`}
              subtitle="NVAPI I2C Port 1 @ 0x68 (Logo + Edge Bar)"
              zone={appState.gpuZone}
              onChange={(next) => onUpdateZone('gpu', next)}
            />
          </TabsContent>
        </Tabs>
      )}
    </div>
  )
}
