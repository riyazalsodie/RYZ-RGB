import { useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Slider } from '@/components/ui/slider'

interface DirectionDial360Props {
  angleDegrees: number
  onChange: (deg: number) => void
}

function getHeadingName(angle: number): string {
  const deg = ((angle % 360) + 360) % 360
  if (deg >= 337.5 || deg < 22.5) return 'East [→]'
  if (deg < 67.5) return 'Southeast [↘]'
  if (deg < 112.5) return 'South [90° ↓]'
  if (deg < 157.5) return 'Southwest [↙]'
  if (deg < 202.5) return 'West [180° ←]'
  if (deg < 247.5) return 'Northwest [↖]'
  if (deg < 292.5) return 'North [270° ↑]'
  return 'Northeast [↗]'
}

export function DirectionDial360({ angleDegrees, onChange }: DirectionDial360Props) {
  const svgRef = useRef<SVGSVGElement | null>(null)
  const [dragging, setDragging] = useState(false)

  const size = 96
  const cx = size / 2
  const cy = size / 2
  const radius = 40
  const arrowLen = radius - 6

  const normalized = ((angleDegrees % 360) + 360) % 360
  const rad = (normalized * Math.PI) / 180
  const tipX = cx + Math.cos(rad) * arrowLen
  const tipY = cy + Math.sin(rad) * arrowLen

  const updateFromPointer = (clientX: number, clientY: number) => {
    const svg = svgRef.current
    if (!svg) return
    const rect = svg.getBoundingClientRect()
    const dx = clientX - (rect.left + rect.width / 2)
    const dy = clientY - (rect.top + rect.height / 2)
    if (dx * dx + dy * dy < 4) return
    let deg = (Math.atan2(dy, dx) * 180) / Math.PI
    if (deg < 0) deg += 360
    onChange(Math.round(deg))
  }

  return (
    <div className="flex items-center gap-4">
      <svg
        ref={svgRef}
        width={size}
        height={size}
        viewBox={`0 0 ${size} ${size}`}
        className="shrink-0 cursor-pointer touch-none select-none"
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId)
          setDragging(true)
          updateFromPointer(e.clientX, e.clientY)
        }}
        onPointerMove={(e) => {
          if (!dragging) return
          updateFromPointer(e.clientX, e.clientY)
        }}
        onPointerUp={(e) => {
          if (e.currentTarget.hasPointerCapture(e.pointerId)) {
            e.currentTarget.releasePointerCapture(e.pointerId)
          }
          setDragging(false)
        }}
      >
        {/* Outer dial body */}
        <circle
          cx={cx}
          cy={cy}
          r={radius}
          fill="#060c09"
          stroke={dragging ? '#34d399' : '#194a2e'}
          strokeWidth={dragging ? 2.2 : 1.75}
        />
        {/* Compass tick marks */}
        {Array.from({ length: 8 }, (_, i) => {
          const deg = i * 45
          const r1 = radius - 2
          const r2 = deg % 90 === 0 ? radius - 9 : radius - 5.5
          const a = (deg * Math.PI) / 180
          return (
            <line
              key={deg}
              x1={cx + Math.cos(a) * r1}
              y1={cy + Math.sin(a) * r1}
              x2={cx + Math.cos(a) * r2}
              y2={cy + Math.sin(a) * r2}
              stroke={deg % 90 === 0 ? '#34d399' : '#21613d'}
              strokeWidth={deg % 90 === 0 ? 1.8 : 1.2}
              strokeLinecap="round"
            />
          )
        })}
        {/* Vector line */}
        <line
          x1={cx}
          y1={cy}
          x2={tipX}
          y2={tipY}
          stroke="#10b981"
          strokeWidth={3}
          strokeLinecap="round"
        />
        {/* Center dot */}
        <circle cx={cx} cy={cy} r={3.5} fill="#10b981" />
        {/* Draggable knob */}
        <circle cx={tipX} cy={tipY} r={7.5} fill="rgba(52,211,153,0.22)" stroke="#34d399" strokeWidth={1.6} />
        <circle cx={tipX} cy={tipY} r={4.2} fill="#ffffff" />
      </svg>

      <div className="flex flex-col gap-2 min-w-0 flex-1 max-w-[260px]">
        <div className="flex items-baseline justify-between gap-2">
          <span className="text-xs font-semibold text-emerald-100 tabular-nums">
            Heading: {Math.round(normalized)}°
          </span>
          <span className="text-[11px] font-medium text-emerald-400">
            {getHeadingName(normalized)}
          </span>
        </div>

        <Slider
          min={0}
          max={360}
          step={1}
          value={[normalized]}
          onValueChange={([v]) => onChange(v)}
        />

        <div className="flex items-center gap-1.5 flex-wrap">
          {[0, 90, 180, 270].map((deg) => (
            <Button
              key={deg}
              type="button"
              size="xs"
              variant={Math.round(normalized) === deg ? 'default' : 'secondary'}
              onClick={() => onChange(deg)}
              className="tabular-nums"
            >
              {deg}°
            </Button>
          ))}
        </div>
      </div>
    </div>
  )
}
