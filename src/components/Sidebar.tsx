import { Bookmark, Monitor, Power, Settings, Sparkles } from 'lucide-react'
import type { NavTab, TelemetryStatus } from '@/types/ryzrgb'
import { cn } from '@/lib/utils'

interface SidebarProps {
  activeTab: NavTab
  onTabChange: (tab: NavTab) => void
  masterPower: boolean
  onTogglePower: () => void
  telemetry: TelemetryStatus
}

const NAV_ITEMS: { id: NavTab; label: string; icon: typeof Sparkles }[] = [
  { id: 'lighting', label: 'Lighting', icon: Sparkles },
  { id: 'presets', label: 'Presets', icon: Bookmark },
  { id: 'preview', label: 'Preview', icon: Monitor },
  { id: 'settings', label: 'Settings', icon: Settings },
]

export function Sidebar({
  activeTab,
  onTabChange,
  masterPower,
  onTogglePower,
  telemetry,
}: SidebarProps) {
  const ready = telemetry.mbConnected || telemetry.gpuConnected
  const activeIndex = Math.max(
    0,
    NAV_ITEMS.findIndex((item) => item.id === activeTab),
  )

  return (
    <aside className="w-[204px] shrink-0 flex flex-col border-r border-border/70 bg-[#060907] p-3.5 gap-4">
      <nav className="relative flex flex-col gap-1">
        {/* Smooth sliding active pill */}
        <div
          aria-hidden="true"
          className="absolute left-0 right-0 h-10 rounded-xl bg-emerald-500/15 border border-emerald-500/30 shadow-[inset_0_0_12px_rgba(16,185,129,0.12)] transition-transform duration-250 ease-[cubic-bezier(0.22,1,0.36,1)] pointer-events-none"
          style={{ transform: `translateY(${activeIndex * 44}px)` }}
        />

        {NAV_ITEMS.map((item) => {
          const Icon = item.icon
          const active = activeTab === item.id
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onTabChange(item.id)}
              className={cn(
                'relative z-10 flex items-center gap-3 h-10 px-3.5 rounded-xl text-[13.5px] font-medium transition-all duration-150 ease-out active:scale-[0.98] cursor-pointer',
                active
                  ? 'text-emerald-300'
                  : 'text-zinc-400 hover:bg-white/5 hover:text-zinc-100',
              )}
            >
              <Icon
                className={cn(
                  'size-4 shrink-0 transition-colors duration-200',
                  active ? 'text-emerald-400' : 'text-zinc-500',
                )}
              />
              <span>{item.label}</span>
            </button>
          )
        })}
      </nav>

      <div className="flex-1" />

      {/* Big friendly Lights On/Off toggle */}
      <button
        type="button"
        onClick={onTogglePower}
        className={cn(
          'flex items-center justify-center gap-2.5 h-11 w-full rounded-full text-[13.5px] font-semibold transition-all duration-200 ease-out active:scale-[0.97] cursor-pointer',
          masterPower
            ? 'bg-emerald-500 text-[#03150c] hover:bg-emerald-400 animate-power-pulse'
            : 'bg-zinc-900 text-zinc-300 border border-zinc-700/80 hover:bg-zinc-800 hover:text-white',
        )}
      >
        <Power className="size-4" />
        {masterPower ? 'Lights On' : 'Lights Off'}
      </button>

      {/* Single subtle status line */}
      <div className="flex items-center justify-center gap-2 text-xs text-muted-foreground pb-1">
        <span
          className={cn(
            'size-2 rounded-full transition-colors duration-300',
            ready ? 'bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.75)]' : 'bg-zinc-600',
          )}
        />
        <span>{ready ? 'Ready' : 'Not Connected'}</span>
      </div>
    </aside>
  )
}
