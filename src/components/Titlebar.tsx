import { useState } from 'react'
import { Minus, Square, Copy, X } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { ryzApi } from '@/lib/tauri'
import type { TelemetryStatus } from '@/types/ryzrgb'

interface TitlebarProps {
  telemetry: TelemetryStatus
}

export function Titlebar({ telemetry }: TitlebarProps) {
  const [maximized, setMaximized] = useState(false)

  const handleToggleMax = async () => {
    const res = await ryzApi.windowToggleMaximize()
    if (res !== null) setMaximized(res)
  }

  return (
    <header className="h-10 shrink-0 flex items-center justify-between border-b border-border/90 bg-[#020503] px-3 select-none">
      {/* Left draggable brand region */}
      <div
        data-tauri-drag-region
        className="flex flex-1 items-center gap-2.5 h-full min-w-0 cursor-default"
      >
        <img
          src="/logo.png"
          alt="RYZ RGB"
          draggable={false}
          data-tauri-drag-region
          className="size-6 rounded-sm object-contain pointer-events-none"
        />
        <span
          data-tauri-drag-region
          className="font-brand text-[16px] tracking-wider text-emerald-400 drop-shadow-[0_0_8px_rgba(16,185,129,0.4)]"
        >
          RYZ RGB
        </span>

        <div data-tauri-drag-region className="hidden sm:flex items-center gap-1.5 ml-3">
          <Badge variant={telemetry.mbConnected ? 'default' : 'destructive'} className="gap-1">
            <span
              className={`size-1.5 rounded-full ${
                telemetry.mbConnected ? 'bg-emerald-400' : 'bg-red-400'
              }`}
            />
            MB {telemetry.mbConnected ? 'ONLINE' : 'OFFLINE'}
          </Badge>
          <Badge variant={telemetry.gpuConnected ? 'default' : 'warning'} className="gap-1">
            <span
              className={`size-1.5 rounded-full ${
                telemetry.gpuConnected ? 'bg-emerald-400' : 'bg-amber-400'
              }`}
            />
            GPU {telemetry.gpuConnected ? 'ONLINE' : 'STANDBY'}
          </Badge>
        </div>

        <div data-tauri-drag-region className="flex-1 h-full" />
      </div>

      {/* Right window controls — outside drag region so clicks always fire */}
      <div className="flex items-center gap-0.5 pl-2">
        <button
          type="button"
          onClick={() => void ryzApi.windowMinimize()}
          title="Minimize"
          className="inline-flex size-8 items-center justify-center rounded-md text-zinc-400 transition-colors cursor-pointer hover:bg-emerald-500/15 hover:text-emerald-300"
        >
          <Minus className="size-3.5" />
        </button>
        <button
          type="button"
          onClick={() => void handleToggleMax()}
          title={maximized ? 'Restore' : 'Maximize'}
          className="inline-flex size-8 items-center justify-center rounded-md text-zinc-400 transition-colors cursor-pointer hover:bg-emerald-500/15 hover:text-emerald-300"
        >
          {maximized ? <Copy className="size-3" /> : <Square className="size-3" />}
        </button>
        <button
          type="button"
          onClick={() => void ryzApi.windowClose()}
          title="Close"
          className="inline-flex size-8 items-center justify-center rounded-md text-zinc-400 transition-colors cursor-pointer hover:bg-red-500/20 hover:text-red-400"
        >
          <X className="size-3.5" />
        </button>
      </div>
    </header>
  )
}
