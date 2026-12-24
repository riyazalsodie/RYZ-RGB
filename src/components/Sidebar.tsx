import {
  Activity,
  Bookmark,
  Cpu,
  Power,
  Save,
  Settings,
  Sliders,
  Tv,
} from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Separator } from '@/components/ui/separator'
import type { NavTab, TelemetryStatus } from '@/types/ryzrgb'
import { cn } from '@/lib/utils'

interface SidebarProps {
  activeTab: NavTab
  onTabChange: (tab: NavTab) => void
  masterPower: boolean
  onTogglePower: () => void
  onSaveConfig: () => void
  telemetry: TelemetryStatus
}

const NAV_ITEMS: { id: NavTab; label: string; icon: typeof Sliders }[] = [
  { id: 'studio', label: 'Lighting Studio', icon: Sliders },
  { id: 'chassis', label: 'Chassis Preview', icon: Tv },
  { id: 'presets', label: 'Saved Presets', icon: Bookmark },
  { id: 'settings', label: 'Settings & Tray', icon: Settings },
  { id: 'telemetry', label: 'Telemetry Stats', icon: Activity },
]

export function Sidebar({
  activeTab,
  onTabChange,
  masterPower,
  onTogglePower,
  onSaveConfig,
  telemetry,
}: SidebarProps) {
  return (
    <aside className="w-[224px] shrink-0 flex flex-col border-r border-border/90 bg-[#030705] p-3 gap-3">
      {/* Navigation */}
      <div className="flex flex-col gap-1">
        <div className="px-2 pb-1 text-[10px] font-semibold tracking-[0.14em] text-emerald-500/80 uppercase">
          Workspace
        </div>
        {NAV_ITEMS.map((item) => {
          const Icon = item.icon
          const active = activeTab === item.id
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onTabChange(item.id)}
              className={cn(
                'flex items-center gap-2.5 h-9 px-3 rounded-md text-xs font-medium transition-all cursor-pointer border',
                active
                  ? 'bg-emerald-500/20 text-emerald-300 border-emerald-500/45 shadow-[inset_0_0_12px_rgba(16,185,129,0.12)]'
                  : 'border-transparent text-zinc-300/85 hover:bg-emerald-950/50 hover:text-emerald-200',
              )}
            >
              <Icon className={cn('size-3.5 shrink-0', active ? 'text-emerald-400' : 'text-zinc-500')} />
              <span className="truncate">{item.label}</span>
            </button>
          )
        })}
      </div>

      <Separator />

      {/* Master Power */}
      <div className="flex flex-col gap-2">
        <div className="px-2 text-[10px] font-semibold tracking-[0.14em] text-emerald-500/80 uppercase">
          Lighting Power
        </div>
        <Button
          onClick={onTogglePower}
          variant={masterPower ? 'default' : 'destructive'}
          className={cn(
            'w-full h-9 justify-center gap-2 tracking-wide',
            masterPower && 'bg-emerald-600 hover:bg-emerald-500 text-[#02120a]',
          )}
        >
          <Power className="size-3.5" />
          {masterPower ? 'LIGHTS ON [ACTIVE]' : 'LIGHTS OFF [MUTED]'}
        </Button>
      </div>

      <Separator />

      {/* Quick Save */}
      <Button
        onClick={onSaveConfig}
        variant="secondary"
        className="w-full h-8 justify-center gap-2"
      >
        <Save className="size-3.5 text-emerald-400" />
        SAVE CONFIG NOW
      </Button>

      <div className="flex-1" />

      <Separator />

      {/* Live Hardware Summary */}
      <div className="rounded-lg border border-border/80 bg-[#050b07] p-2.5 flex flex-col gap-1.5 text-[11px]">
        <div className="flex items-center gap-1.5 text-[10px] font-semibold tracking-[0.12em] text-emerald-500/85 uppercase mb-0.5">
          <Cpu className="size-3" />
          System Hardware
        </div>
        <div className="flex justify-between gap-2">
          <span className="text-muted-foreground">MB</span>
          <span className="text-emerald-300 font-medium truncate">MSI B550M</span>
        </div>
        <div className="flex justify-between gap-2">
          <span className="text-muted-foreground">GPU</span>
          <span
            className="text-emerald-300 font-medium truncate max-w-[130px]"
            title={telemetry.gpuInfo.name}
          >
            {telemetry.gpuInfo.shortName}
          </span>
        </div>
        <div className="flex justify-between gap-2">
          <span className="text-muted-foreground">Bright</span>
          <span className="text-sky-300 font-medium tabular-nums">
            MB {telemetry.activeMbBrightness}% | GPU {telemetry.activeGpuBrightness}%
          </span>
        </div>
        <div className="flex justify-between gap-2">
          <span className="text-muted-foreground">Stream</span>
          <span className="text-sky-300 font-medium tabular-nums">
            {telemetry.streamRateFps === 33 ? 30 : telemetry.streamRateFps} FPS
          </span>
        </div>
        <div className="flex justify-between gap-2">
          <span className="text-muted-foreground">RAM</span>
          <span className="text-zinc-200 font-medium tabular-nums">
            {telemetry.ramMb > 0 ? `${telemetry.ramMb.toFixed(1)} MB` : '—'}
          </span>
        </div>
      </div>
    </aside>
  )
}
