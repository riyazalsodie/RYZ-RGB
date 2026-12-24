import { useState } from 'react'
import { ChevronDown, Plus, X } from 'lucide-react'
import { DirectionDial360 } from '@/components/DirectionDial360'
import { Button } from '@/components/ui/button'
import { Card, CardContent } from '@/components/ui/card'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Slider } from '@/components/ui/slider'
import { Switch } from '@/components/ui/switch'
import {
  colorToHex,
  EFFECTS,
  FEATURED_EFFECTS,
  hexToColor,
  QUICK_PALETTES,
  type ZoneConfig,
} from '@/types/ryzrgb'
import { cn } from '@/lib/utils'

interface ZoneControlCardProps {
  zone: ZoneConfig
  onChange: (next: ZoneConfig) => void
  gpuControls?: {
    gpuName: string
    independent: boolean
    gpuBrightness: number
    onToggleIndependent: (enabled: boolean) => void
    onChangeGpuBrightness: (brightness: number) => void
  }
}

const BRIGHTNESS_PRESETS = [
  { label: 'Off', value: 0 },
  { label: '25%', value: 25 },
  { label: '50%', value: 50 },
  { label: '100%', value: 100 },
]

const FAN_LED_PRESETS = [8, 12, 16, 24]

export function ZoneControlCard({ zone, onChange, gpuControls }: ZoneControlCardProps) {
  const [moreOpen, setMoreOpen] = useState(false)

  const update = (patch: Partial<ZoneConfig>) => {
    onChange({ ...zone, ...patch })
  }

  const paletteCount = Math.max(2, Math.min(6, zone.palette.count))
  const activeColors = zone.palette.colors.slice(0, paletteCount)

  const updateColor = (index: number, hex: string) => {
    const colors = [...zone.palette.colors]
    colors[index] = hexToColor(hex)
    onChange({ ...zone, palette: { ...zone.palette, colors } })
  }

  const addColor = () => {
    if (paletteCount >= 6) return
    onChange({
      ...zone,
      palette: { ...zone.palette, count: paletteCount + 1 },
    })
  }

  const removeColor = (index: number) => {
    if (paletteCount <= 2) return
    const colors = [...zone.palette.colors]
    colors.splice(index, 1)
    colors.push({ r: 0.2, g: 0.45, b: 1, a: 1 })
    onChange({
      ...zone,
      palette: { count: paletteCount - 1, colors },
    })
  }

  const applyQuickPalette = (hexes: string[]) => {
    const colors = [...zone.palette.colors]
    hexes.forEach((h, i) => {
      if (i < 6) colors[i] = hexToColor(h)
    })
    onChange({
      ...zone,
      palette: {
        count: Math.max(2, Math.min(6, hexes.length)),
        colors,
      },
    })
  }

  const getTileGradient = (eff: (typeof FEATURED_EFFECTS)[number]): string => {
    if (eff.dynamic === 'solid') {
      const c = colorToHex(activeColors[0] ?? { r: 0.06, g: 0.72, b: 0.5, a: 1 })
      if (eff.id === 4) {
        return `linear-gradient(90deg, #07120d, ${c}, #07120d)`
      }
      return c
    }
    if (eff.dynamic === 'flow') {
      const hexes = activeColors.map(colorToHex)
      return hexes.length >= 2 ? `linear-gradient(90deg, ${hexes.join(', ')})` : hexes[0]
    }
    return eff.gradient
  }

  return (
    <div className="flex flex-col gap-3.5">
      {/* Card 1: Effect Picker */}
      <Card className="rounded-xl border-border/80">
        <CardContent className="p-4 flex flex-col gap-3.5">
          <div className="flex items-center justify-between gap-3 flex-wrap">
            <h3 className="text-[14px] font-semibold text-foreground">Effect</h3>
            <div className="w-48">
              <Select
                value={String(zone.effect)}
                onValueChange={(v) => update({ effect: Number(v) })}
              >
                <SelectTrigger className="h-8 rounded-lg bg-[#070b09]">
                  <SelectValue placeholder="All 34 effects" />
                </SelectTrigger>
                <SelectContent>
                  {EFFECTS.map((eff) => (
                    <SelectItem key={eff.id} value={String(eff.id)}>
                      {eff.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5">
            {FEATURED_EFFECTS.map((eff) => {
              const selected = zone.effect === eff.id
              return (
                <button
                  key={eff.id}
                  type="button"
                  onClick={() => update({ effect: eff.id })}
                  className={cn(
                    'flex flex-col gap-2 rounded-xl border p-2.5 text-left transition-all duration-180 ease-out cursor-pointer hover:-translate-y-0.5 active:scale-[0.97]',
                    selected
                      ? 'border-emerald-400 bg-emerald-500/12 shadow-[0_0_0_1px_rgba(52,211,153,0.4),0_6px_18px_rgba(16,185,129,0.12)]'
                      : 'border-border/70 bg-[#070b09] hover:border-emerald-500/40 hover:bg-[#0d1511]',
                  )}
                >
                  <div
                    className="h-3.5 w-full rounded-full transition-all duration-200"
                    style={{ background: getTileGradient(eff) }}
                  />
                  <div className="flex items-center justify-between gap-1.5">
                    <span
                      className={cn(
                        'text-xs font-medium truncate transition-colors',
                        selected ? 'text-emerald-200' : 'text-zinc-200',
                      )}
                    >
                      {eff.label}
                    </span>
                    {selected && (
                      <span className="size-1.5 rounded-full bg-emerald-400 shrink-0 animate-pop-in" />
                    )}
                  </div>
                </button>
              )
            })}
          </div>
        </CardContent>
      </Card>

      {/* Card 2: Colors */}
      <Card className="rounded-xl border-border/80">
        <CardContent className="p-4 flex flex-col gap-3.5">
          <div className="flex items-center justify-between gap-3 flex-wrap">
            <h3 className="text-[14px] font-semibold text-foreground">Colors</h3>
            <div className="flex items-center gap-1.5 flex-wrap">
              {QUICK_PALETTES.map((pal) => (
                <button
                  key={pal.name}
                  type="button"
                  onClick={() => applyQuickPalette(pal.hexes)}
                  className="inline-flex items-center gap-1.5 rounded-full border border-border/80 bg-[#070b09] px-2.5 py-1 text-[11px] text-zinc-300 transition-all duration-150 ease-out active:scale-95 cursor-pointer hover:border-emerald-500/45 hover:text-white"
                >
                  <span className="flex -space-x-1">
                    {pal.hexes.slice(0, 3).map((hex, i) => (
                      <span
                        key={i}
                        className="size-2.5 rounded-full border border-black/60"
                        style={{ backgroundColor: hex }}
                      />
                    ))}
                  </span>
                  {pal.name}
                </button>
              ))}
            </div>
          </div>

          <div className="flex items-center gap-3 flex-wrap">
            {activeColors.map((col, idx) => {
              const hex = colorToHex(col)
              return (
                <div key={idx} className="relative group animate-pop-in">
                  <input
                    type="color"
                    value={hex}
                    onChange={(e) => updateColor(idx, e.target.value)}
                    title={`Color ${idx + 1} (${hex.toUpperCase()})`}
                    className="ryz-color-circle size-10 block hover:scale-110 active:scale-95"
                  />
                  {paletteCount > 2 && (
                    <button
                      type="button"
                      onClick={() => removeColor(idx)}
                      title="Remove color"
                      className="absolute -top-1 -right-1 size-4 rounded-full bg-zinc-900 border border-zinc-600 text-zinc-300 hidden group-hover:flex items-center justify-center cursor-pointer hover:bg-red-500 hover:border-red-400 hover:text-white"
                    >
                      <X className="size-2.5" />
                    </button>
                  )}
                </div>
              )
            })}

            {paletteCount < 6 && (
              <button
                type="button"
                onClick={addColor}
                title="Add color"
                className="size-10 rounded-full border-2 border-dashed border-zinc-700 bg-transparent text-zinc-400 flex items-center justify-center transition-colors cursor-pointer hover:border-emerald-400 hover:text-emerald-300"
              >
                <Plus className="size-4" />
              </button>
            )}
          </div>
        </CardContent>
      </Card>

      {/* Card 3: Brightness & Speed */}
      <Card className="rounded-xl border-border/80">
        <CardContent className="p-4 flex flex-col gap-5">
          {/* Brightness */}
          <div className="flex flex-col gap-2.5">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[14px] font-semibold text-foreground">Brightness</span>
              <span className="font-mono text-xs font-semibold text-emerald-300 tabular-nums">
                {zone.brightness}%
              </span>
            </div>
            <Slider
              min={0}
              max={100}
              step={1}
              value={[zone.brightness]}
              onValueChange={([v]) => update({ brightness: v })}
            />
            <div className="flex items-center gap-1.5">
              {BRIGHTNESS_PRESETS.map((p) => (
                <Button
                  key={p.value}
                  type="button"
                  size="xs"
                  variant={zone.brightness === p.value ? 'default' : 'secondary'}
                  onClick={() => update({ brightness: p.value })}
                  className="rounded-full px-3 font-mono tabular-nums"
                >
                  {p.label}
                </Button>
              ))}
            </div>
          </div>

          {/* Separate GPU Brightness (only shown in All Lights mode) */}
          {gpuControls && (
            <div className="border-t border-border/60 pt-4 flex flex-col gap-3">
              <div className="flex items-center justify-between gap-4">
                <div className="flex flex-col">
                  <span className="text-[13px] font-medium text-foreground">
                    Separate GPU Brightness
                  </span>
                  <span className="text-xs text-muted-foreground">
                    Adjust {gpuControls.gpuName} independently from case fans
                  </span>
                </div>
                <Switch
                  checked={gpuControls.independent}
                  onCheckedChange={gpuControls.onToggleIndependent}
                />
              </div>

              {gpuControls.independent && (
                <div className="flex flex-col gap-2 rounded-lg bg-[#070b09] border border-border/60 px-3.5 py-3">
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-medium text-zinc-200">
                      {gpuControls.gpuName} Brightness
                    </span>
                    <span className="font-mono text-xs font-semibold text-emerald-300 tabular-nums">
                      {gpuControls.gpuBrightness}%
                    </span>
                  </div>
                  <Slider
                    min={0}
                    max={100}
                    step={1}
                    value={[gpuControls.gpuBrightness]}
                    onValueChange={([v]) => gpuControls.onChangeGpuBrightness(v)}
                  />
                </div>
              )}
            </div>
          )}

          {/* Speed */}
          <div className="border-t border-border/60 pt-4 flex flex-col gap-2.5">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[14px] font-semibold text-foreground">Speed</span>
              <span className="font-mono text-xs font-semibold text-emerald-300 tabular-nums">
                {zone.speed.toFixed(1)}x
              </span>
            </div>
            <Slider
              min={0.1}
              max={3.0}
              step={0.1}
              value={[zone.speed]}
              onValueChange={([v]) => update({ speed: Number(v.toFixed(1)) })}
            />
            <div className="flex items-center justify-between text-[11px] text-muted-foreground">
              <span>Slow</span>
              <span>Fast</span>
            </div>
          </div>
        </CardContent>
      </Card>

      {/* Collapsible More Options */}
      <div className="rounded-xl border border-border/70 bg-card overflow-hidden">
        <button
          type="button"
          onClick={() => setMoreOpen((v) => !v)}
          className="w-full flex items-center justify-between px-4 py-3 text-xs font-medium text-zinc-300 hover:bg-white/4 hover:text-white transition-colors cursor-pointer"
        >
          <span>More Options (Direction, Angle & Fan LEDs)</span>
          <ChevronDown
            className={cn(
              'size-4 text-zinc-400 transition-transform duration-200',
              moreOpen && 'rotate-180',
            )}
          />
        </button>

        <div className="accordion-grid" data-open={moreOpen}>
          <div className="accordion-inner">
            <div className="border-t border-border/60 p-4 grid grid-cols-1 md:grid-cols-2 gap-6">
              <div className="flex flex-col gap-4">
                <DirectionDial360
                  angleDegrees={zone.angleDegrees}
                  onChange={(deg) => update({ angleDegrees: deg })}
                />

                <div className="flex flex-col gap-2">
                  <span className="text-xs font-medium text-zinc-300">Flow Direction</span>
                  <div className="relative inline-grid grid-cols-2 rounded-lg border border-border/80 bg-[#070b09] p-1 w-[196px]">
                    <div
                      aria-hidden="true"
                      className="absolute top-1 bottom-1 left-1 w-[calc(50%-4px)] rounded-md bg-emerald-500 transition-transform duration-250 ease-[cubic-bezier(0.22,1,0.36,1)] pointer-events-none"
                      style={{ transform: zone.direction === 0 ? 'translateX(0%)' : 'translateX(100%)' }}
                    />
                    <button
                      type="button"
                      onClick={() => update({ direction: 0 })}
                      className={cn(
                        'relative z-10 py-1.5 rounded-md text-xs font-medium transition-colors duration-200 cursor-pointer active:scale-[0.97]',
                        zone.direction === 0 ? 'text-[#03150c]' : 'text-zinc-400 hover:text-white',
                      )}
                    >
                      Forward
                    </button>
                    <button
                      type="button"
                      onClick={() => update({ direction: 1 })}
                      className={cn(
                        'relative z-10 py-1.5 rounded-md text-xs font-medium transition-colors duration-200 cursor-pointer active:scale-[0.97]',
                        zone.direction === 1 ? 'text-[#03150c]' : 'text-zinc-400 hover:text-white',
                      )}
                    >
                      Reverse
                    </button>
                  </div>
                </div>
              </div>

              <div className="flex flex-col gap-5 justify-center">
                <div className="flex flex-col gap-2">
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-medium text-zinc-300">Wave Spacing</span>
                    <span className="font-mono text-xs text-emerald-300 tabular-nums">
                      {zone.waveWidth.toFixed(1)}
                    </span>
                  </div>
                  <Slider
                    min={0.2}
                    max={3.0}
                    step={0.1}
                    value={[zone.waveWidth]}
                    onValueChange={([v]) => update({ waveWidth: Number(v.toFixed(1)) })}
                  />
                </div>

                <div className="flex flex-col gap-2">
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-medium text-zinc-300">LEDs per Fan</span>
                    <span className="font-mono text-xs text-emerald-300 tabular-nums">
                      {zone.ledsPerFan}
                    </span>
                  </div>
                  <Slider
                    min={4}
                    max={32}
                    step={1}
                    value={[zone.ledsPerFan]}
                    onValueChange={([v]) => update({ ledsPerFan: v })}
                  />
                  <div className="flex items-center gap-1.5">
                    {FAN_LED_PRESETS.map((n) => (
                      <Button
                        key={n}
                        type="button"
                        size="xs"
                        variant={zone.ledsPerFan === n ? 'default' : 'secondary'}
                        onClick={() => update({ ledsPerFan: n })}
                        className="rounded-full px-2.5 font-mono"
                      >
                        {n}
                      </Button>
                    ))}
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  )
}
