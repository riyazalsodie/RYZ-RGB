import { Cpu, Gauge, RefreshCw, ShieldCheck, Zap } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import type { TelemetryStatus } from '@/types/ryzrgb'

interface TelemetryTabProps {
  telemetry: TelemetryStatus
  onResyncMb: () => void
  onWakeGpu: () => void
}

function MetricRow({
  label,
  value,
  valueClass = 'text-emerald-300',
}: {
  label: string
  value: string
  valueClass?: string
}) {
  return (
    <div className="flex items-center justify-between gap-4 py-1.5 border-b border-border/50 last:border-b-0">
      <span className="text-[11px] text-muted-foreground">{label}</span>
      <span className={`text-xs font-medium text-right break-all tabular-nums ${valueClass}`}>
        {value}
      </span>
    </div>
  )
}

export function TelemetryTab({ telemetry, onResyncMb, onWakeGpu }: TelemetryTabProps) {
  const { gpuInfo } = telemetry
  const subSysHex = gpuInfo.isValid
    ? `0x${gpuInfo.subSysId.toString(16).toUpperCase().padStart(8, '0')}`
    : 'N/A'

  return (
    <div className="flex flex-col gap-4">
      <h2 className="text-xs font-bold tracking-[0.12em] uppercase text-emerald-400">
        Hardware Telemetry & Diagnostics
      </h2>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        {/* Motherboard HID Card */}
        <Card>
          <CardHeader className="pb-2">
            <div className="flex items-center justify-between gap-2">
              <CardTitle className="flex items-center gap-1.5 text-[11px]">
                <Cpu className="size-3.5" />
                Motherboard HID Controller
              </CardTitle>
              <Badge variant={telemetry.mbConnected ? 'default' : 'destructive'}>
                {telemetry.mbConnected ? 'ONLINE' : 'OFFLINE'}
              </Badge>
            </div>
          </CardHeader>
          <CardContent className="flex flex-col gap-3">
            <div>
              <MetricRow label="Model" value="MSI B550M PRO-VDH (USB HID)" />
              <MetricRow label="Target VID : PID" value="0x1462 : 0x7C95" />
              <MetricRow
                label="Protocol"
                value={telemetry.mbInSync ? 'Report 0x53 ARGB (725B) Synced' : 'Report 0x52 Standby'}
                valueClass={telemetry.mbInSync ? 'text-emerald-300' : 'text-amber-300'}
              />
              <MetricRow label="Active Brightness" value={`${telemetry.activeMbBrightness}%`} />
              <MetricRow label="USB Frames Streamed" value={`${telemetry.mbPackets.toLocaleString()} Packets`} />
              <MetricRow
                label="Consecutive Errors"
                value={String(telemetry.mbErrors)}
                valueClass={telemetry.mbErrors > 0 ? 'text-red-400' : 'text-emerald-300'}
              />
            </div>

            <Button size="sm" variant="secondary" onClick={onResyncMb}>
              <RefreshCw className="size-3.5" />
              Re-sync Motherboard HID
            </Button>
          </CardContent>
        </Card>

        {/* GPU NVAPI Card */}
        <Card>
          <CardHeader className="pb-2">
            <div className="flex items-center justify-between gap-2">
              <CardTitle className="flex items-center gap-1.5 text-[11px]">
                <Zap className="size-3.5" />
                Graphics Card (DXGI / NVAPI)
              </CardTitle>
              <Badge variant={telemetry.gpuConnected ? 'default' : 'warning'}>
                {telemetry.gpuConnected ? 'ONLINE' : 'STANDBY / ARMED'}
              </Badge>
            </div>
          </CardHeader>
          <CardContent className="flex flex-col gap-3">
            <div>
              <MetricRow
                label="Adapter"
                value={gpuInfo.isValid ? `${gpuInfo.isMsi ? 'MSI ' : ''}${gpuInfo.name}` : 'Scanning...'}
              />
              <MetricRow label="Subsystem Vendor" value={`${subSysHex} (${gpuInfo.subvendor})`} />
              <MetricRow
                label="Dedicated VRAM"
                value={gpuInfo.isValid ? `${gpuInfo.dedicatedVramMb.toLocaleString()} MB` : 'N/A'}
              />
              <MetricRow
                label="GPU Brightness Mode"
                value={`${telemetry.activeGpuBrightness}% (${
                  telemetry.gpuIndependentBrightness ? 'Separate' : 'Synced'
                })`}
              />
              <MetricRow
                label="I2C Frames Streamed"
                value={`${telemetry.gpuPackets.toLocaleString()} Packets`}
              />
              <MetricRow
                label="Consecutive Errors"
                value={String(telemetry.gpuErrors)}
                valueClass={telemetry.gpuErrors > 0 ? 'text-red-400' : 'text-emerald-300'}
              />
            </div>

            <Button size="sm" variant="secondary" onClick={onWakeGpu}>
              <Zap className="size-3.5 text-emerald-400" />
              Wake / Re-sync GPU RGB
            </Button>
          </CardContent>
        </Card>
      </div>

      {/* Engine Metrics */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="flex items-center gap-1.5 text-[11px]">
            <Gauge className="size-3.5" />
            Runtime & Engine Telemetry
          </CardTitle>
        </CardHeader>
        <CardContent className="grid grid-cols-1 sm:grid-cols-3 gap-3">
          <div className="rounded-md border border-border/70 bg-[#040906] p-3">
            <div className="text-[10px] uppercase tracking-wider text-muted-foreground">
              Worker Dispatch Rate
            </div>
            <div className="text-lg font-bold text-emerald-300 mt-1 tabular-nums">
              {telemetry.liveFps.toFixed(1)} FPS
            </div>
          </div>
          <div className="rounded-md border border-border/70 bg-[#040906] p-3">
            <div className="text-[10px] uppercase tracking-wider text-muted-foreground">
              Process RAM Usage
            </div>
            <div className="text-lg font-bold text-sky-300 mt-1 tabular-nums">
              {telemetry.ramMb > 0 ? `${telemetry.ramMb.toFixed(1)} MB` : 'N/A'}
            </div>
          </div>
          <div className="rounded-md border border-border/70 bg-[#040906] p-3 flex flex-col justify-between">
            <div className="text-[10px] uppercase tracking-wider text-muted-foreground">
              Architecture
            </div>
            <div className="flex items-center gap-1.5 text-xs font-semibold text-emerald-300 mt-1">
              <ShieldCheck className="size-4" />
              Rust + Tauri v2 + shadcn/ui
            </div>
          </div>
        </CardContent>
      </Card>
    </div>
  )
}
