import { useEffect, useState } from 'react'
import { Badge } from '@/components/ui/badge'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { ryzApi } from '@/lib/tauri'
import { rgbTupleToCss, type PreviewFrame, type TelemetryStatus } from '@/types/ryzrgb'

interface ChassisPreviewTabProps {
  telemetry: TelemetryStatus
}

const EMPTY_FRAME: PreviewFrame = {
  fan1: Array.from({ length: 12 }, () => [0, 0, 0]),
  fan2: Array.from({ length: 12 }, () => [0, 0, 0]),
  strip: Array.from({ length: 24 }, () => [0, 0, 0]),
  gpuRgb: [0, 0, 0],
  angleDegrees: 0,
  direction: 0,
  activeGpuBrightness: 0,
  gpuIndependentBrightness: true,
  masterPower: false,
}

function FanRing({
  cx,
  cy,
  leds,
  label,
  sublabel,
}: {
  cx: number
  cy: number
  leds: [number, number, number][]
  label: string
  sublabel: string
}) {
  return (
    <g>
      <circle cx={cx} cy={cy} r={80} fill="#060c09" stroke="#154d2d" strokeWidth={2} />
      <circle cx={cx} cy={cy} r={34} fill="#030705" stroke="#103620" strokeWidth={1.5} />
      {leds.map((rgb, idx) => {
        const angle = (idx / Math.max(leds.length, 1)) * Math.PI * 2
        const x = cx + Math.cos(angle) * 58
        const y = cy + Math.sin(angle) * 58
        const col = rgbTupleToCss(rgb)
        return (
          <circle
            key={idx}
            cx={x}
            cy={y}
            r={14}
            fill={col}
            style={{ filter: rgb[0] + rgb[1] + rgb[2] > 18 ? `drop-shadow(0 0 6px ${col})` : undefined }}
          />
        )
      })}
      <circle cx={cx} cy={cy} r={22} fill="#07100b" stroke="#1c5c37" strokeWidth={1.5} />
      <text x={cx} y={cy + 4} textAnchor="middle" fill="#6ee7b7" fontSize="10" fontWeight="600">
        ARGB
      </text>
      <text x={cx} y={cy + 104} textAnchor="middle" fill="#dcfce7" fontSize="12" fontWeight="600">
        {label}
      </text>
      <text x={cx} y={cy + 120} textAnchor="middle" fill="#6b8f78" fontSize="10">
        {sublabel}
      </text>
    </g>
  )
}

export function ChassisPreviewTab({ telemetry }: ChassisPreviewTabProps) {
  const [frame, setFrame] = useState<PreviewFrame>(EMPTY_FRAME)

  // Poll backend preview snapshot at ~30 FPS only while this tab is mounted
  useEffect(() => {
    let active = true
    const tick = async () => {
      const next = await ryzApi.getPreviewFrame()
      if (active && next) setFrame(next)
    }
    void tick()
    const id = window.setInterval(() => void tick(), 33)
    return () => {
      active = false
      window.clearInterval(id)
    }
  }, [])

  const gpuColor = frame.masterPower ? rgbTupleToCss(frame.gpuRgb) : 'rgb(8,12,10)'
  const gpuRingColor = frame.masterPower ? rgbTupleToCss(frame.gpuRgb, 0.6) : 'rgba(20,180,100,0.28)'
  const flowRad = (frame.angleDegrees * Math.PI) / 180
  const radarCx = 795
  const radarCy = 122
  const radarTipX = radarCx + Math.cos(flowRad) * 26
  const radarTipY = radarCy + Math.sin(flowRad) * 26

  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between gap-2 flex-wrap">
        <h2 className="text-xs font-bold tracking-[0.12em] uppercase text-emerald-400">
          Real-Time Chassis Flow Canvas
        </h2>
        <div className="flex items-center gap-2">
          <Badge variant={frame.masterPower ? 'default' : 'destructive'}>
            {frame.masterPower ? 'LIVE HARDWARE MIRROR' : 'POWER MUTED'}
          </Badge>
          <Badge variant="info">
            Heading {Math.round(frame.angleDegrees)}° • {frame.direction === 0 ? 'FWD' : 'REV'}
          </Badge>
        </div>
      </div>

      <Card className="overflow-hidden">
        <CardHeader className="pb-2">
          <CardTitle className="text-[11px]">
            Synchronized 30 FPS Spatial Buffer View
          </CardTitle>
        </CardHeader>
        <CardContent>
          <div className="rounded-lg border border-emerald-500/30 bg-[#030604] p-3">
            <svg viewBox="0 0 880 410" className="w-full h-auto block">
              {/* Chassis outer frame */}
              <rect
                x={12}
                y={12}
                width={856}
                height={386}
                rx={14}
                fill="#040806"
                stroke="#143d26"
                strokeWidth={1.5}
              />

              {/* Top 24-LED ARGB Strip */}
              <text x={42} y={36} fill="#6b8f78" fontSize="10" fontWeight="600">
                TOP CASE ARGB STRIP (24 SEGMENTS)
              </text>
              <rect x={40} y={44} width={672} height={22} rx={5} fill="#08110c" stroke="#18472c" />
              {frame.strip.map((rgb, idx) => {
                const segW = 664 / 24
                const x = 44 + idx * segW
                const col = rgbTupleToCss(rgb)
                return (
                  <rect
                    key={idx}
                    x={x + 1}
                    y={48}
                    width={segW - 2}
                    height={14}
                    rx={2.5}
                    fill={col}
                  />
                )
              })}

              {/* 360-degree Propagation Vector Radar */}
              <circle cx={radarCx} cy={radarCy} r={36} fill="#060c09" stroke="#10b981" strokeWidth={2} />
              <circle cx={radarCx} cy={radarCy} r={16} fill="none" stroke="#184d30" strokeWidth={1} />
              <line
                x1={radarCx}
                y1={radarCy}
                x2={radarTipX}
                y2={radarTipY}
                stroke="#34d399"
                strokeWidth={3}
                strokeLinecap="round"
              />
              <circle cx={radarTipX} cy={radarTipY} r={4.5} fill="#ffffff" />
              <circle cx={radarCx} cy={radarCy} r={3} fill="#10b981" />
              <text x={radarCx} y={radarCy + 54} textAnchor="middle" fill="#a7f3d0" fontSize="10.5">
                Flow Vector
              </text>

              {/* Rear Fan JRAINBOW1 */}
              <FanRing
                cx={160}
                cy={225}
                leds={frame.fan1}
                label="JRAINBOW1 (Rear)"
                sublabel="Header 0 • 12-LED Ring"
              />

              {/* Front Fan JRAINBOW2 */}
              <FanRing
                cx={390}
                cy={225}
                leds={frame.fan2}
                label="JRAINBOW2 (Front)"
                sublabel="Header 1 • 12-LED Ring"
              />

              {/* MSI GPU Card Preview */}
              <g>
                <rect
                  x={526}
                  y={192}
                  width={308}
                  height={112}
                  rx={10}
                  fill="#0a120d"
                  stroke="#1c5c37"
                  strokeWidth={1.8}
                />
                <text x={542} y={214} fill="#34d399" fontSize="11.5" fontWeight="700">
                  {telemetry.gpuInfo.shortName}
                </text>
                <text x={818} y={214} textAnchor="end" fill="#6b8f78" fontSize="9.5">
                  {telemetry.gpuInfo.dedicatedVramMb > 0
                    ? `${telemetry.gpuInfo.dedicatedVramMb} MB`
                    : 'NVAPI'}
                </text>
                {/* Dual Torx fans */}
                <circle cx={608} cy={254} r={28} fill="#050907" stroke={gpuRingColor} strokeWidth={2.2} />
                <circle cx={608} cy={254} r={10} fill="#0a140e" stroke="#18472c" />
                <circle cx={752} cy={254} r={28} fill="#050907" stroke={gpuRingColor} strokeWidth={2.2} />
                <circle cx={752} cy={254} r={10} fill="#0a140e" stroke="#18472c" />
                {/* RGB Edge Lightbar */}
                <rect
                  x={542}
                  y={289}
                  width={276}
                  height={8}
                  rx={4}
                  fill={gpuColor}
                  style={{
                    filter:
                      frame.masterPower &&
                      frame.gpuRgb[0] + frame.gpuRgb[1] + frame.gpuRgb[2] > 18
                        ? `drop-shadow(0 0 8px ${gpuColor})`
                        : undefined,
                  }}
                />
                <text x={680} y={329} textAnchor="middle" fill="#dcfce7" fontSize="12" fontWeight="600">
                  GPU Bright: {frame.activeGpuBrightness}% (
                  {frame.gpuIndependentBrightness ? 'Separate' : 'Synced'})
                </text>
                <text x={680} y={345} textAnchor="middle" fill="#6b8f78" fontSize="10">
                  NVAPI I2C Port 1 @ 0x68
                </text>
              </g>
            </svg>
          </div>
        </CardContent>
      </Card>
    </div>
  )
}
