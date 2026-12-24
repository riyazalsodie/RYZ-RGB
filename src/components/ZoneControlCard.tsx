import { ArrowLeft, ArrowRight, Compass, Palette, Sparkles } from 'lucide-react'
import { DirectionDial360 } from '@/components/DirectionDial360'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Slider } from '@/components/ui/slider'
import { colorToHex, EFFECTS, hexToColor, type ZoneConfig } from '@/types/ryzrgb'

interface ZoneControlCardProps {
  title: string
  subtitle?: string
  zone: ZoneConfig
  onChange: (next: ZoneConfig) => void
}

const BRIGHTNESS_PRESETS = [0, 25, 50, 75, 100]

export function ZoneControlCard({ title, subtitle, zone, onChange }: ZoneControlCardProps) {
  const update = (patch: Partial<ZoneConfig>) => {
    onChange({ ...zone, ...patch })
  }

  const updatePaletteCount = (count: number) => {
    onChange({
      ...zone,
      palette: {
        ...zone.palette,
        count: Math.max(2, Math.min(6, count)),
      },
    })
  }

  const updatePaletteColor = (index: number, hex: string) => {
    const colors = [...zone.palette.colors]
    colors[index] = hexToColor(hex)
    onChange({
      ...zone,
      palette: {
        ...zone.palette,
        colors,
      },
    })
  }

  const paletteCount = Math.max(2, Math.min(6, zone.palette.count))

  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-baseline justify-between gap-2 px-0.5">
        <h2 className="text-xs font-bold tracking-[0.12em] uppercase text-emerald-400">
          {title}
        </h2>
        {subtitle && <span className="text-[11px] text-muted-foreground">{subtitle}</span>}
      </div>

      {/* Effect & Dynamics */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="flex items-center gap-1.5 text-[11px]">
            <Sparkles className="size-3.5" />
            Effect & Dynamics
          </CardTitle>
        </CardHeader>
        <CardContent className="grid grid-cols-1 lg:grid-cols-2 gap-5">
          {/* Left column: Preset + Brightness */}
          <div className="flex flex-col gap-4">
            <div className="flex flex-col gap-2">
              <Label>Lighting Preset</Label>
              <Select
                value={String(zone.effect)}
                onValueChange={(v) => update({ effect: Number(v) })}
              >
                <SelectTrigger>
                  <SelectValue placeholder="Select an effect" />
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

            <div className="flex flex-col gap-2.5">
              <div className="flex items-center justify-between">
                <Label>Brightness (Perceptual Gamma)</Label>
                <span className="text-xs font-semibold text-emerald-300 tabular-nums">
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
              <div className="flex items-center gap-1.5 flex-wrap">
                {BRIGHTNESS_PRESETS.map((pct) => (
                  <Button
                    key={pct}
                    type="button"
                    size="xs"
                    variant={zone.brightness === pct ? 'default' : 'secondary'}
                    onClick={() => update({ brightness: pct })}
                    className="tabular-nums"
                  >
                    {pct}%
                  </Button>
                ))}
              </div>
            </div>
          </div>

          {/* Right column: Speed, Density, LEDs per fan */}
          <div className="flex flex-col gap-3.5">
            <div className="flex flex-col gap-2">
              <div className="flex items-center justify-between">
                <Label>Flow Speed</Label>
                <span className="text-xs font-semibold text-emerald-300 tabular-nums">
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
            </div>

            <div className="flex flex-col gap-2">
              <div className="flex items-center justify-between">
                <Label>Wave Density</Label>
                <span className="text-xs font-semibold text-emerald-300 tabular-nums">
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
                <Label>LEDs Per Fan</Label>
                <span className="text-xs font-semibold text-emerald-300 tabular-nums">
                  {zone.ledsPerFan} LEDs
                </span>
              </div>
              <Slider
                min={4}
                max={32}
                step={1}
                value={[zone.ledsPerFan]}
                onValueChange={([v]) => update({ ledsPerFan: v })}
              />
            </div>
          </div>
        </CardContent>
      </Card>

      {/* Direction Compass & Inversion */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="flex items-center gap-1.5 text-[11px]">
            <Compass className="size-3.5" />
            360° Direction Compass & Propagation
          </CardTitle>
        </CardHeader>
        <CardContent className="grid grid-cols-1 lg:grid-cols-2 gap-5 items-center">
          <DirectionDial360
            angleDegrees={zone.angleDegrees}
            onChange={(deg) => update({ angleDegrees: deg })}
          />

          <div className="flex flex-col gap-2.5">
            <Label>Flow Propagation Inversion</Label>
            <div className="flex items-center gap-2">
              <Button
                type="button"
                size="default"
                variant={zone.direction === 0 ? 'default' : 'secondary'}
                onClick={() => update({ direction: 0 })}
                className="flex-1"
              >
                <ArrowRight className="size-3.5" />
                FORWARD
              </Button>
              <Button
                type="button"
                size="default"
                variant={zone.direction === 1 ? 'default' : 'secondary'}
                onClick={() => update({ direction: 1 })}
                className="flex-1"
              >
                <ArrowLeft className="size-3.5" />
                REVERSE
              </Button>
            </div>
          </div>
        </CardContent>
      </Card>

      {/* Custom Palette Studio */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="flex items-center gap-1.5 text-[11px]">
            <Palette className="size-3.5" />
            Palette Studio
          </CardTitle>
        </CardHeader>
        <CardContent className="flex flex-col sm:flex-row sm:items-center gap-4">
          <div className="flex flex-col gap-2 w-44 shrink-0">
            <div className="flex items-center justify-between">
              <Label>Active Colors</Label>
              <span className="text-xs font-semibold text-emerald-300 tabular-nums">
                {paletteCount}
              </span>
            </div>
            <Slider
              min={2}
              max={6}
              step={1}
              value={[paletteCount]}
              onValueChange={([v]) => updatePaletteCount(v)}
            />
          </div>

          <div className="flex flex-wrap items-center gap-2.5">
            {Array.from({ length: paletteCount }, (_, i) => {
              const color = zone.palette.colors[i] ?? { r: 1, g: 1, b: 1, a: 1 }
              const hex = colorToHex(color)
              return (
                <label
                  key={i}
                  className="flex items-center gap-2 rounded-md border border-border/80 bg-[#040906] px-2 py-1.5 cursor-pointer hover:border-emerald-500/50 transition-colors"
                >
                  <input
                    type="color"
                    value={hex}
                    onChange={(e) => updatePaletteColor(i, e.target.value)}
                    className="ryz-color-picker size-6"
                  />
                  <div className="flex flex-col">
                    <span className="text-[10px] font-semibold text-emerald-400">C{i + 1}</span>
                    <span className="text-[10px] text-muted-foreground uppercase tabular-nums">
                      {hex}
                    </span>
                  </div>
                </label>
              )
            })}
          </div>
        </CardContent>
      </Card>
    </div>
  )
}
