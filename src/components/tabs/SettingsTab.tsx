import { FolderOpen, RefreshCw, Save, Upload } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import type { AppSettings } from '@/types/ryzrgb'

interface SettingsTabProps {
  settings: AppSettings
  configPath: string
  onUpdateSettings: (next: AppSettings) => void
  onSaveConfig: () => void
  onReloadConfig: () => void
  onResyncMb: () => void
}

const STREAM_RATES: { label: string; value: number }[] = [
  { label: '30 FPS (Standard)', value: 33 },
  { label: '60 FPS (Smooth)', value: 60 },
  { label: '100 FPS (Peak)', value: 100 },
]

export function SettingsTab({
  settings,
  configPath,
  onUpdateSettings,
  onSaveConfig,
  onReloadConfig,
  onResyncMb,
}: SettingsTabProps) {
  const update = (patch: Partial<AppSettings>) => {
    onUpdateSettings({ ...settings, ...patch })
  }

  return (
    <div className="flex flex-col gap-4">
      <h2 className="text-xs font-bold tracking-[0.12em] uppercase text-emerald-400">
        Preferences & System Integration
      </h2>

      {/* System Tray */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-[11px]">System Tray Integration</CardTitle>
        </CardHeader>
        <CardContent className="flex flex-col gap-3">
          <div className="flex items-center justify-between gap-4">
            <Label htmlFor="min-tray" className="text-xs text-foreground">
              Minimize to System Tray on minimize button
            </Label>
            <Switch
              id="min-tray"
              checked={settings.minimizeToTray}
              onCheckedChange={(v) => update({ minimizeToTray: v })}
            />
          </div>
          <div className="flex items-center justify-between gap-4">
            <Label htmlFor="close-tray" className="text-xs text-foreground">
              Close to System Tray instead of exiting
            </Label>
            <Switch
              id="close-tray"
              checked={settings.closeToTray}
              onCheckedChange={(v) => update({ closeToTray: v })}
            />
          </div>
        </CardContent>
      </Card>

      {/* Windows Boot Startup */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-[11px]">Windows Boot Startup (Registry)</CardTitle>
        </CardHeader>
        <CardContent className="flex flex-col gap-3">
          <div className="flex items-center justify-between gap-4">
            <Label htmlFor="auto-start" className="text-xs text-foreground">
              Launch RYZ RGB on Windows Startup
            </Label>
            <Switch
              id="auto-start"
              checked={settings.autoStartup}
              onCheckedChange={(v) => update({ autoStartup: v })}
            />
          </div>
          {settings.autoStartup && (
            <div className="flex items-center justify-between gap-4">
              <Label htmlFor="start-min" className="text-xs text-foreground">
                Start minimized directly to System Tray
              </Label>
              <Switch
                id="start-min"
                checked={settings.startMinimized}
                onCheckedChange={(v) => update({ startMinimized: v })}
              />
            </div>
          )}
        </CardContent>
      </Card>

      {/* Configuration Storage */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="flex items-center gap-1.5 text-[11px]">
            <FolderOpen className="size-3.5" />
            Configuration Storage & Compatibility
          </CardTitle>
        </CardHeader>
        <CardContent className="flex flex-col gap-3">
          <div className="rounded-md border border-border/70 bg-[#040906] px-3 py-2 text-[11px] text-emerald-200/90 break-all">
            {configPath}
          </div>
          <div className="flex items-center gap-2.5 flex-wrap">
            <Button size="sm" onClick={onSaveConfig}>
              <Save className="size-3.5" />
              Save Configuration to Disk
            </Button>
            <Button size="sm" variant="secondary" onClick={onReloadConfig}>
              <Upload className="size-3.5" />
              Reload Configuration from Disk
            </Button>
          </div>
        </CardContent>
      </Card>

      {/* Hardware Streaming */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-[11px]">Hardware Streaming Engine</CardTitle>
        </CardHeader>
        <CardContent className="flex flex-col gap-3.5">
          <div className="flex flex-col gap-2">
            <Label>USB Frame Rate Dispatch</Label>
            <div className="flex items-center gap-2 flex-wrap">
              {STREAM_RATES.map((rate) => {
                const selected =
                  rate.value === 33
                    ? settings.streamRateFps === 33 || settings.streamRateFps === 30
                    : settings.streamRateFps === rate.value
                return (
                  <Button
                    key={rate.value}
                    type="button"
                    size="sm"
                    variant={selected ? 'default' : 'secondary'}
                    onClick={() => update({ streamRateFps: rate.value })}
                  >
                    {rate.label}
                  </Button>
                )
              })}
            </div>
          </div>

          <div className="flex items-center justify-between gap-4">
            <Label htmlFor="auto-heal" className="text-xs text-foreground">
              Auto-heal USB HID handle on sleep wake / port stalls
            </Label>
            <Switch
              id="auto-heal"
              checked={settings.autoHealUsb}
              onCheckedChange={(v) => update({ autoHealUsb: v })}
            />
          </div>

          <div>
            <Button size="sm" variant="outline" onClick={onResyncMb}>
              <RefreshCw className="size-3.5" />
              Force USB Controller Re-synchronization
            </Button>
          </div>
        </CardContent>
      </Card>
    </div>
  )
}
