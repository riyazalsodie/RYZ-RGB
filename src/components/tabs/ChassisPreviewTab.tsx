import { useEffect, useState } from 'react'
import { Card, CardContent } from '@/components/ui/card'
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
}: {
  cx: number
  cy: number
  leds: [number, number, number][]
  label: string
}) {
  return (
    <g>
      <circle cx={cx} cy={cy} r={80} fill="#080e0a" stroke="#1e3829" strokeWidth={2} />
      <circle cx={cx} cy={cy} r={34} fill="#050806" stroke="#172c20" strokeWidth={1.5} />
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
            style={{
              filter: rgb[0] + rgb[1] + rgb[2] > 18 ? `drop-shadow(0 0 7px ${col})` : undefined,
            }}
          />
        )
      })}
      <circle cx={cx} cy={cy} r={22} fill="#0a120e" stroke="#244432" strokeWidth={1.5} />
      <text x={cx} y={cy + 106} textAnchor="middle" fill="#e5eee8" fontSize="13" fontWeight="600">
        {label}
      </text>
    </g>
  )
}

export function ChassisPreviewTab({ telemetry }: ChassisPreviewTabProps) {
  const [frame, setFrame] = useState<PreviewFrame>(EMPTY_FRAME)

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

  const gpuColor = frame.masterPower ? rgbTupleToCss(frame.gpuRgb) : 'rgb(14,20,16)'
  const gpuRingColor = frame.masterPower ? rgbTupleToCss(frame.gpuRgb, 0.55) : 'rgba(60,90,72,0.35)'
  const flowRad = (frame.angleDegrees * Math.PI) / 180
  const radarCx = 790
  const radarCy = 114
  const radarTipX = radarCx + Math.cos(flowRad) * 24
  const radarTipY = radarCy + Math.sin(flowRad) * 24

  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between gap-2 flex-wrap">
        <h2 className="text-lg font-semibold text-foreground">Preview</h2>
        <span className="text-xs text-muted-foreground">
          {frame.masterPower ? 'Live lighting view' : 'Lights are off'}
        </span>
      </div>

      <Card className="rounded-xl border-border/80 overflow-hidden">
        <CardContent className="p-4">
          <div className="rounded-xl border border-border/70 bg-[#050806] p-3">
            <svg viewBox="0 0 880 390" className="w-full h-auto block">
              <rect
                x={12}
                y={12}
                width={856}
                height={366}
                rx={16}
                fill="#070c09"
                stroke="#1c3126"
                strokeWidth={1.5}
              />

              {/* Top Light Strip */}
              <text x={44} y={40} fill="#8fa698" fontSize="12" fontWeight="500">
                Case Top Strip
              </text>
              <rect x={42} y={50} width={664} height={22} rx={11} fill="#0c140f" stroke="#1f3829" />
              {frame.strip.map((rgb, idx) => {
                const segW = 656 / 24
                const x = 46 + idx * segW
                return (
                  <rect
                    key={idx}
                    x={x + 1}
                    y={54}
                    width={segW - 2}
                    height={14}
                    rx={4}
                    fill={rgbTupleToCss(rgb)}
                  />
                )
              })}

              {/* Flow Direction Radar */}
              <circle cx={radarCx} cy={radarCy} r={34} fill="#080e0a" stroke="#244432" strokeWidth={2} />
              <line
                x1={radarCx}
                y1={radarCy}
                x2={radarTipX}
                y2={radarTipY}
                stroke="#10b981"
                strokeWidth={3}
                strokeLinecap="round"
              />
              <circle cx={radarTipX} cy={radarTipY} r={4.5} fill="#ffffff" />
              <circle cx={radarCx} cy={radarCy} r={3} fill="#10b981" />
              <text x={radarCx} y={radarCy + 52} textAnchor="middle" fill="#8fa698" fontSize="11.5">
                Flow Direction
              </text>

              {/* Rear Fans */}
              <FanRing cx={160} cy={218} leds={frame.fan1} label="Rear Fans" />

              {/* Front Fans */}
              <FanRing cx={390} cy={218} leds={frame.fan2} label="Front Fans" />

              {/* Graphics Card */}
              <g>
                <rect
                  x={526}
                  y={184}
                  width={308}
                  height={112}
                  rx={12}
                  fill="#0c140f"
                  stroke="#223e2e"
                  strokeWidth={1.8}
                />
                <text x={544} y={208} fill="#e5eee8" fontSize="13" fontWeight="600">
                  {telemetry.gpuInfo.shortName}
                </text>
                <circle cx={608} cy={246} r={26} fill="#060b08" stroke={gpuRingColor} strokeWidth={2.2} />
                <circle cx={608} cy={246} r={9} fill="#0c140f" stroke="#1e3829" />
                <circle cx={752} cy={246} r={26} fill="#060b08" stroke={gpuRingColor} strokeWidth={2.2} />
                <circle cx={752} cy={246} r={9} fill="#0c140f" stroke="#1e3829" />
                <rect
                  x={544}
                  y={280}
                  width={272}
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
                <text x={680} y={324} textAnchor="middle" fill="#e5eee8" fontSize="13" fontWeight="600">
                  Graphics Card • {frame.activeGpuBrightness}%
                </text>
              </g>
            </svg>
          </div>
        </CardContent>
      </Card>
    </div>
  )
}
