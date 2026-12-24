import { Zap } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import { Slider } from '@/components/ui/slider'
import { Switch } from '@/components/ui/switch'
import type { TelemetryStatus } from '@/types/ryzrgb'

interface GpuBrightnessCardProps {
  independent: boolean
  gpuBrightness: number
  masterBrightness: number
  telemetry: TelemetryStatus
  onToggleIndependent: (enabled: boolean) => void
  onChangeBrightness: (brightness: number) => void
  onWakeGpu: () => void
}

const PRESETS = [0, 25, 50, 75, 100]

export function GpuBrightnessCard({
  independent,
  gpuBrightness,
  masterBrightness,
  telemetry,
  onToggleIndependent,
  onChangeBrightness,
  onWakeGpu,
}: GpuBrightnessCardProps) {
  return (
    <Card className="border-emerald-500/30">
      <CardHeader className="pb-2">
        <div className="flex items-center justify-between gap-2 flex-wrap">
          <CardTitle className="flex items-center gap-1.5 text-[11px]">
            <Zap className="size-3.5" />
            Dedicated Graphics Card (GPU) Brightness
          </CardTitle>
          <Badge variant={telemetry.gpuConnected ? 'default' : 'warning'}>
            NVAPI I2C {telemetry.gpuConnected ? 'ARMED @ 0x68' : 'SEARCHING'}
          </Badge>
        </div>
      </CardHeader>
      <CardContent className="flex flex-col gap-3.5">
        <div className="flex items-center justify-between gap-3">
          <div className="flex flex-col gap-0.5">
            <Label htmlFor="gpu-indep-switch" className="text-xs text-foreground">
              Separate GPU Brightness from Motherboard & Fans
            </Label>
            <span className="text-[11px] text-muted-foreground">
              Target: {telemetry.gpuInfo.shortName} ({telemetry.gpuInfo.subvendor})
            </span>
          </div>
          <Switch
            id="gpu-indep-switch"
            checked={independent}
            onCheckedChange={onToggleIndependent}
          />
        </div>

        {independent ? (
          <div className="flex flex-col gap-2.5 rounded-md border border-border/70 bg-[#040906] p-3">
            <div className="flex items-center justify-between">
              <Label>GPU Independent Brightness</Label>
              <span className="text-xs font-semibold text-emerald-300 tabular-nums">
                {gpuBrightness}%
              </span>
            </div>
            <Slider
              min={0}
              max={100}
              step={1}
              value={[gpuBrightness]}
              onValueChange={([v]) => onChangeBrightness(v)}
            />
            <div className="flex items-center gap-1.5 flex-wrap">
              {PRESETS.map((pct) => (
                <Button
                  key={pct}
                  type="button"
                  size="xs"
                  variant={gpuBrightness === pct ? 'default' : 'secondary'}
                  onClick={() => onChangeBrightness(pct)}
                  className="tabular-nums"
                >
                  {pct}%
                </Button>
              ))}
              <Button
                type="button"
                size="xs"
                variant="outline"
                onClick={() => onChangeBrightness(masterBrightness)}
              >
                Match MB ({masterBrightness}%)
              </Button>
            </div>
          </div>
        ) : (
          <div className="flex items-center justify-between gap-3 rounded-md border border-border/70 bg-[#040906] px-3 py-2 text-xs text-muted-foreground">
            <span>
              GPU brightness linked to Master ({masterBrightness}%).
            </span>
            <Button
              type="button"
              size="xs"
              variant="outline"
              onClick={() => {
                onChangeBrightness(masterBrightness)
                onToggleIndependent(true)
              }}
            >
              Unlink
            </Button>
          </div>
        )}

        <div className="flex items-center gap-3 flex-wrap">
          <Button type="button" size="sm" variant="secondary" onClick={onWakeGpu}>
            <Zap className="size-3.5 text-emerald-400" />
            Turn On / Wake GPU RGB Hardware
          </Button>
          <span className="text-[11px] text-muted-foreground">
            Port 1 @ 0x68 • Packets: {telemetry.gpuPackets.toLocaleString()}
          </span>
        </div>
      </CardContent>
    </Card>
  )
}
