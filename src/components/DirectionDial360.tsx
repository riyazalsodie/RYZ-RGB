import { useRef, useState } from 'react'
import { Button } from '@/components/ui/button'

interface DirectionDial360Props {
  angleDegrees: number
  onChange: (deg: number) => void
}

function getHeadingName(angle: number): string {
  const deg = ((angle % 360) + 360) % 360
  if (deg >= 337.5 || deg < 22.5) return 'Right'
  if (deg < 67.5) return 'Down-Right'
  if (deg < 112.5) return 'Down'
  if (deg < 157.5) return 'Down-Left'
  if (deg < 202.5) return 'Left'
  if (deg < 247.5) return 'Up-Left'
  if (deg < 292.5) return 'Up'
  return 'Up-Right'
}

export function DirectionDial360({ angleDegrees, onChange }: DirectionDial360Props) {
  const svgRef = useRef<SVGSVGElement | null>(null)
  const [dragging, setDragging] = useState(false)

  const size = 84
  const cx = size / 2
  const cy = size / 2
  const radius = 35
  const arrowLen = radius - 5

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
        <circle
          cx={cx}
          cy={cy}
          r={radius}
          fill="#070c09"
          stroke={dragging ? '#34d399' : '#244032'}
          strokeWidth={dragging ? 2 : 1.5}
        />
        {Array.from({ length: 4 }, (_, i) => {
          const deg = i * 90
          const r1 = radius - 2
          const r2 = radius - 7
          const a = (deg * Math.PI) / 180
          return (
            <line
              key={deg}
              x1={cx + Math.cos(a) * r1}
              y1={cy + Math.sin(a) * r1}
              x2={cx + Math.cos(a) * r2}
              y2={cy + Math.sin(a) * r2}
              stroke="#3b6e52"
              strokeWidth={1.6}
              strokeLinecap="round"
            />
          )
        })}
        <line
          x1={cx}
          y1={cy}
          x2={tipX}
          y2={tipY}
          stroke="#10b981"
          strokeWidth={2.8}
          strokeLinecap="round"
        />
        <circle cx={cx} cy={cy} r={3} fill="#10b981" />
        <circle cx={tipX} cy={tipY} r={5.5} fill="#ffffff" stroke="#10b981" strokeWidth={2} />
      </svg>

      <div className="flex flex-col gap-2">
        <div className="text-xs text-zinc-200">
          Angle{' '}
          <span className="font-mono font-semibold text-emerald-300 tabular-nums">
            {Math.round(normalized)}°
          </span>{' '}
          <span className="text-muted-foreground">({getHeadingName(normalized)})</span>
        </div>
        <div className="flex items-center gap-1.5 flex-wrap">
          {[0, 90, 180, 270].map((deg) => (
            <Button
              key={deg}
              type="button"
              size="xs"
              variant={Math.round(normalized) === deg ? 'default' : 'secondary'}
              onClick={() => onChange(deg)}
              className="font-mono tabular-nums"
            >
              {deg}°
            </Button>
          ))}
        </div>
      </div>
    </div>
  )
}
