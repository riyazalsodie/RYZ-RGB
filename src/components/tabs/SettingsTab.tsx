import { useState } from 'react'
import { ChevronDown, RefreshCw, Save, Upload, Zap } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Card, CardContent } from '@/components/ui/card'
import { Switch } from '@/components/ui/switch'
import type { AppSettings, TelemetryStatus } from '@/types/ryzrgb'
import { cn } from '@/lib/utils'

interface SettingsTabProps {
  settings: AppSettings
  telemetry: TelemetryStatus
  configPath: string
  onUpdateSettings: (next: AppSettings) => void
  onSaveConfig: () => void
  onReloadConfig: () => void
  onResyncMb: () => void
  onWakeGpu: () => void
}

function SettingRow({
  label,
  description,
  checked,
  onCheckedChange,
}: {
  label: string
  description?: string
  checked: boolean
  onCheckedChange: (v: boolean) => void
}) {
  return (
    <div className="flex items-center justify-between gap-4 py-2.5 border-b border-border/50 last:border-b-0">
      <div className="flex flex-col gap-0.5">
        <span className="text-[13px] font-medium text-foreground">{label}</span>
        {description && <span className="text-xs text-muted-foreground">{description}</span>}
      </div>
      <Switch checked={checked} onCheckedChange={onCheckedChange} />
    </div>
  )
}

export function SettingsTab({
  settings,
  telemetry,
  configPath,
  onUpdateSettings,
  onSaveConfig,
  onReloadConfig,
  onResyncMb,
  onWakeGpu,
}: SettingsTabProps) {
  const [hwOpen, setHwOpen] = useState(false)

  const update = (patch: Partial<AppSettings>) => {
    onUpdateSettings({ ...settings, ...patch })
  }

  const isEco = settings.streamRateFps === 33 || settings.streamRateFps === 30

  return (
    <div className="flex flex-col gap-4">
      <h2 className="text-lg font-semibold text-foreground">Settings</h2>

      {/* General */}
      <Card className="rounded-xl border-border/80">
        <CardContent className="p-4 flex flex-col gap-1">
          <h3 className="text-[14px] font-semibold text-foreground mb-1">General</h3>
          <SettingRow
            label="Start with Windows"
            description="Automatically launch RYZ RGB when you sign in"
            checked={settings.autoStartup}
            onCheckedChange={(v) => update({ autoStartup: v })}
          />
          {settings.autoStartup && (
            <SettingRow
              label="Start hidden in system tray"
              checked={settings.startMinimized}
              onCheckedChange={(v) => update({ startMinimized: v })}
            />
          )}
          <SettingRow
            label="Keep running in tray when minimized"
            checked={settings.minimizeToTray}
            onCheckedChange={(v) => update({ minimizeToTray: v })}
          />
          <SettingRow
            label="Keep running in tray when closed"
            checked={settings.closeToTray}
            onCheckedChange={(v) => update({ closeToTray: v })}
          />
        </CardContent>
      </Card>

      {/* Performance */}
      <Card className="rounded-xl border-border/80">
        <CardContent className="p-4 flex flex-col gap-4">
          <h3 className="text-[14px] font-semibold text-foreground">Performance</h3>

          <div className="flex items-center justify-between gap-4 flex-wrap">
            <div className="flex flex-col gap-0.5">
              <span className="text-[13px] font-medium text-foreground">Animation Smoothness</span>
              <span className="text-xs text-muted-foreground">
                Eco uses less CPU; Smooth looks extra fluid
              </span>
            </div>
            <div className="relative inline-grid grid-cols-2 rounded-full border border-border/80 bg-[#070b09] p-1 w-[240px]">
              <div
                aria-hidden="true"
                className="absolute top-1 bottom-1 left-1 w-[calc(50%-4px)] rounded-full bg-emerald-500 transition-transform duration-250 ease-[cubic-bezier(0.22,1,0.36,1)] pointer-events-none"
                style={{ transform: isEco ? 'translateX(0%)' : 'translateX(100%)' }}
              />
              <button
                type="button"
                onClick={() => update({ streamRateFps: 33 })}
                className={cn(
                  'relative z-10 py-1 rounded-full text-xs font-medium transition-colors duration-200 cursor-pointer active:scale-[0.97]',
                  isEco ? 'text-[#03150c]' : 'text-zinc-400 hover:text-white',
                )}
              >
                30 FPS (Eco)
              </button>
              <button
                type="button"
                onClick={() => update({ streamRateFps: 60 })}
                className={cn(
                  'relative z-10 py-1 rounded-full text-xs font-medium transition-colors duration-200 cursor-pointer active:scale-[0.97]',
                  !isEco ? 'text-[#03150c]' : 'text-zinc-400 hover:text-white',
                )}
              >
                60 FPS (Smooth)
              </button>
            </div>
          </div>

          <div className="border-t border-border/50 pt-2">
            <SettingRow
              label="Auto-reconnect USB after sleep"
              description="Recovers your lights automatically when your PC wakes up"
              checked={settings.autoHealUsb}
              onCheckedChange={(v) => update({ autoHealUsb: v })}
            />
          </div>
        </CardContent>
      </Card>

      {/* Config File */}
      <Card className="rounded-xl border-border/80">
        <CardContent className="p-4 flex flex-col gap-3">
          <div className="flex items-center justify-between gap-3 flex-wrap">
            <div>
              <h3 className="text-[14px] font-semibold text-foreground">Config File</h3>
              <p className="font-mono text-[11px] text-muted-foreground mt-0.5 break-all">
                {configPath}
              </p>
            </div>
            <div className="flex items-center gap-2">
              <Button size="sm" onClick={onSaveConfig}>
                <Save className="size-3.5" />
                Save Config
              </Button>
              <Button size="sm" variant="secondary" onClick={onReloadConfig}>
                <Upload className="size-3.5" />
                Reload Config
              </Button>
            </div>
          </div>
        </CardContent>
      </Card>

      {/* Collapsible Hardware & Troubleshooting */}
      <div className="rounded-xl border border-border/70 bg-card overflow-hidden">
        <button
          type="button"
          onClick={() => setHwOpen((v) => !v)}
          className="w-full flex items-center justify-between px-4 py-3 text-xs font-medium text-zinc-300 hover:bg-white/4 hover:text-white transition-colors cursor-pointer"
        >
          <span>Hardware & Troubleshooting</span>
          <ChevronDown
            className={cn(
              'size-4 text-zinc-400 transition-transform duration-200',
              hwOpen && 'rotate-180',
            )}
          />
        </button>

        <div className="accordion-grid" data-open={hwOpen}>
          <div className="accordion-inner">
            <div className="border-t border-border/60 p-4 flex flex-col gap-4">
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3 text-xs">
                <div className="rounded-lg border border-border/60 bg-[#070b09] p-3 flex flex-col gap-1.5">
                  <span className="text-muted-foreground">Motherboard</span>
                  <span className="font-medium text-foreground">
                    MSI B550M •{' '}
                    <span className={telemetry.mbConnected ? 'text-emerald-400' : 'text-amber-400'}>
                      {telemetry.mbConnected ? 'Connected' : 'Searching'}
                    </span>
                  </span>
                  <span className="font-mono text-[11px] text-muted-foreground">
                    Packets: {telemetry.mbPackets.toLocaleString()}
                  </span>
                </div>

                <div className="rounded-lg border border-border/60 bg-[#070b09] p-3 flex flex-col gap-1.5">
                  <span className="text-muted-foreground">Graphics Card</span>
                  <span className="font-medium text-foreground truncate" title={telemetry.gpuInfo.name}>
                    {telemetry.gpuInfo.shortName}
                    {telemetry.gpuInfo.dedicatedVramMb > 0
                      ? ` (${telemetry.gpuInfo.dedicatedVramMb} MB)`
                      : ''}
                  </span>
                  <span className="font-mono text-[11px] text-muted-foreground">
                    {telemetry.gpuConnected ? 'Connected' : 'Standby'} • Packets:{' '}
                    {telemetry.gpuPackets.toLocaleString()}
                  </span>
                </div>

                <div className="rounded-lg border border-border/60 bg-[#070b09] p-3 flex justify-between items-center">
                  <span className="text-muted-foreground">Live Update Rate</span>
                  <span className="font-mono font-semibold text-emerald-300">
                    {telemetry.liveFps.toFixed(1)} FPS
                  </span>
                </div>

                <div className="rounded-lg border border-border/60 bg-[#070b09] p-3 flex justify-between items-center">
                  <span className="text-muted-foreground">Memory Usage</span>
                  <span className="font-mono font-semibold text-sky-300">
                    {telemetry.ramMb > 0 ? `${telemetry.ramMb.toFixed(1)} MB` : '—'}
                  </span>
                </div>
              </div>

              <div className="flex items-center gap-2.5 flex-wrap">
                <Button size="sm" variant="secondary" onClick={onResyncMb}>
                  <RefreshCw className="size-3.5" />
                  Reconnect PC Lights
                </Button>
                <Button size="sm" variant="secondary" onClick={onWakeGpu}>
                  <Zap className="size-3.5 text-emerald-400" />
                  Wake GPU Lights
                </Button>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  )
}
