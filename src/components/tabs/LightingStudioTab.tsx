import { Save } from 'lucide-react'
import { ZoneControlCard } from '@/components/ZoneControlCard'
import { Button } from '@/components/ui/button'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import type { AppState, TelemetryStatus, ZoneConfig, ZoneKey } from '@/types/ryzrgb'
import { cn } from '@/lib/utils'

interface LightingStudioTabProps {
  appState: AppState
  telemetry: TelemetryStatus
  onToggleSyncAll: (syncAll: boolean) => void
  onUpdateZone: (zone: ZoneKey, config: ZoneConfig) => void
  onToggleGpuIndependent: (enabled: boolean) => void
  onChangeGpuBrightness: (brightness: number) => void
  onSaveConfig: () => void
}

export function LightingStudioTab({
  appState,
  telemetry,
  onToggleSyncAll,
  onUpdateZone,
  onToggleGpuIndependent,
  onChangeGpuBrightness,
  onSaveConfig,
}: LightingStudioTabProps) {
  return (
    <div className="flex flex-col gap-4">
      {/* Clean Top Row */}
      <div className="flex items-center justify-between gap-3 flex-wrap">
        <div className="relative inline-grid grid-cols-2 rounded-full border border-border/80 bg-[#0b100d] p-1 w-[216px]">
          <div
            aria-hidden="true"
            className="absolute top-1 bottom-1 left-1 w-[calc(50%-4px)] rounded-full bg-emerald-500 transition-transform duration-250 ease-[cubic-bezier(0.22,1,0.36,1)] pointer-events-none"
            style={{ transform: appState.syncAll ? 'translateX(0%)' : 'translateX(100%)' }}
          />
          <button
            type="button"
            onClick={() => onToggleSyncAll(true)}
            className={cn(
              'relative z-10 py-1.5 rounded-full text-xs font-semibold transition-colors duration-200 cursor-pointer active:scale-[0.97]',
              appState.syncAll ? 'text-[#03150c]' : 'text-zinc-400 hover:text-white',
            )}
          >
            All Lights
          </button>
          <button
            type="button"
            onClick={() => onToggleSyncAll(false)}
            className={cn(
              'relative z-10 py-1.5 rounded-full text-xs font-semibold transition-colors duration-200 cursor-pointer active:scale-[0.97]',
              !appState.syncAll ? 'text-[#03150c]' : 'text-zinc-400 hover:text-white',
            )}
          >
            Per Device
          </button>
        </div>

        <div className="flex items-center gap-2">
          <span className="rounded-full border border-border/70 bg-[#0b100d] px-3 py-1 text-[11px] text-muted-foreground">
            {telemetry.gpuInfo.shortName}
          </span>
          <Button
            type="button"
            size="sm"
            variant="secondary"
            onClick={onSaveConfig}
            className="rounded-full px-3"
          >
            <Save className="size-3.5" />
            Save
          </Button>
        </div>
      </div>

      {appState.syncAll ? (
        <div key="sync-all" className="animate-tab-enter">
          <ZoneControlCard
            zone={appState.masterZone}
            onChange={(next) => onUpdateZone('master', next)}
            gpuControls={{
              gpuName: telemetry.gpuInfo.shortName,
              independent: appState.gpuIndependentBrightness,
              gpuBrightness: appState.gpuZone.brightness,
              onToggleIndependent: onToggleGpuIndependent,
              onChangeGpuBrightness,
            }}
          />
        </div>
      ) : (
        <div key="per-device" className="animate-tab-enter">
          <Tabs defaultValue="zone1" className="w-full">
            <TabsList className="rounded-full p-1 bg-[#0b100d] border-border/80">
              <TabsTrigger value="zone1" className="rounded-full px-4 transition-all duration-200">
                Rear Fans
              </TabsTrigger>
              <TabsTrigger value="zone2" className="rounded-full px-4 transition-all duration-200">
                Front Fans
              </TabsTrigger>
              <TabsTrigger value="gpu" className="rounded-full px-4 transition-all duration-200">
                Graphics Card
              </TabsTrigger>
            </TabsList>
            <TabsContent value="zone1" className="animate-tab-enter">
              <ZoneControlCard
                zone={appState.zone1}
                onChange={(next) => onUpdateZone('zone1', next)}
              />
            </TabsContent>
            <TabsContent value="zone2" className="animate-tab-enter">
              <ZoneControlCard
                zone={appState.zone2}
                onChange={(next) => onUpdateZone('zone2', next)}
              />
            </TabsContent>
            <TabsContent value="gpu" className="animate-tab-enter">
              <ZoneControlCard
                zone={appState.gpuZone}
                onChange={(next) => onUpdateZone('gpu', next)}
              />
            </TabsContent>
          </Tabs>
        </div>
      )}
    </div>
  )
}
