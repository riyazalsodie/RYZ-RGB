import { useState } from 'react'
import { Minus, Square, Copy, X } from 'lucide-react'
import { ryzApi } from '@/lib/tauri'

export function Titlebar() {
  const [maximized, setMaximized] = useState(false)

  const handleToggleMax = async () => {
    const res = await ryzApi.windowToggleMaximize()
    if (res !== null) setMaximized(res)
  }

  return (
    <header className="h-11 shrink-0 flex items-center justify-between border-b border-border/70 bg-[#050806] px-4 select-none">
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
          className="font-brand text-[15px] tracking-wider text-emerald-400"
        >
          RYZ RGB
        </span>
        <div data-tauri-drag-region className="flex-1 h-full" />
      </div>

      {/* Right window controls */}
      <div className="flex items-center gap-1 pl-2">
        <button
          type="button"
          onClick={() => void ryzApi.windowMinimize()}
          title="Minimize"
          className="inline-flex size-8 items-center justify-center rounded-lg text-zinc-400 transition-colors cursor-pointer hover:bg-white/8 hover:text-white"
        >
          <Minus className="size-3.5" />
        </button>
        <button
          type="button"
          onClick={() => void handleToggleMax()}
          title={maximized ? 'Restore' : 'Maximize'}
          className="inline-flex size-8 items-center justify-center rounded-lg text-zinc-400 transition-colors cursor-pointer hover:bg-white/8 hover:text-white"
        >
          {maximized ? <Copy className="size-3" /> : <Square className="size-3" />}
        </button>
        <button
          type="button"
          onClick={() => void ryzApi.windowClose()}
          title="Close"
          className="inline-flex size-8 items-center justify-center rounded-lg text-zinc-400 transition-colors cursor-pointer hover:bg-red-500/20 hover:text-red-400"
        >
          <X className="size-3.5" />
        </button>
      </div>
    </header>
  )
}
