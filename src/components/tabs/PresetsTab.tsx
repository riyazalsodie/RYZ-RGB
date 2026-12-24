import { useState } from 'react'
import { BookmarkPlus, Check, Trash2 } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { colorToHex, EFFECTS, type CustomProfile } from '@/types/ryzrgb'

interface PresetsTabProps {
  profiles: CustomProfile[]
  onSaveProfile: (name: string) => void
  onApplyProfile: (index: number) => void
  onDeleteProfile: (index: number) => void
}

export function PresetsTab({
  profiles,
  onSaveProfile,
  onApplyProfile,
  onDeleteProfile,
}: PresetsTabProps) {
  const [name, setName] = useState('Cyberpunk Drift')

  const handleSave = () => {
    const trimmed = name.trim()
    if (!trimmed) return
    onSaveProfile(trimmed)
  }

  return (
    <div className="flex flex-col gap-4">
      <h2 className="text-xs font-bold tracking-[0.12em] uppercase text-emerald-400">
        Custom Presets & Effect Profiles
      </h2>

      {/* Save new profile */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-[11px]">Save Current Active Effect</CardTitle>
        </CardHeader>
        <CardContent className="flex items-center gap-3 flex-wrap sm:flex-nowrap">
          <Input
            value={name}
            onChange={(e) => setName(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') handleSave()
            }}
            placeholder="Profile name..."
            className="max-w-sm"
          />
          <Button onClick={handleSave} className="shrink-0">
            <BookmarkPlus className="size-3.5" />
            SAVE AS NEW PRESET
          </Button>
        </CardContent>
      </Card>

      {/* Saved profiles list */}
      <div className="flex items-center justify-between px-0.5">
        <span className="text-[11px] font-medium text-emerald-400/90">
          Saved Profiles Registry ({profiles.length} Profiles)
        </span>
      </div>

      <div className="flex flex-col gap-2.5">
        {profiles.length === 0 ? (
          <Card>
            <CardContent className="py-8 text-center text-xs text-muted-foreground">
              No saved profiles yet. Save your active lighting setup above.
            </CardContent>
          </Card>
        ) : (
          profiles.map((prof, idx) => {
            const effName =
              EFFECTS.find((e) => e.id === prof.zone.effect)?.name ?? `Effect #${prof.zone.effect}`
            const count = Math.max(2, Math.min(6, prof.zone.palette.count))
            return (
              <Card key={`${prof.name}-${idx}`} className="hover:border-emerald-500/40 transition-colors">
                <CardContent className="py-3 px-4 flex items-center justify-between gap-4 flex-wrap">
                  <div className="flex flex-col gap-1.5 min-w-0 flex-1">
                    <div className="flex items-center gap-2.5 flex-wrap">
                      <span className="text-sm font-semibold text-foreground">{prof.name}</span>
                      <Badge variant="secondary" className="text-[10px]">
                        {prof.zone.brightness}%
                      </Badge>
                      <Badge variant="secondary" className="text-[10px]">
                        {prof.zone.speed.toFixed(1)}x
                      </Badge>
                      <Badge variant="secondary" className="text-[10px]">
                        {prof.zone.ledsPerFan} LEDs
                      </Badge>
                    </div>
                    <div className="flex items-center gap-3 flex-wrap">
                      <span className="text-[11px] text-muted-foreground truncate max-w-[360px]">
                        {effName}
                      </span>
                      <div className="flex items-center gap-1.5">
                        {Array.from({ length: count }, (_, c) => {
                          const col = prof.zone.palette.colors[c]
                          if (!col) return null
                          const hex = colorToHex(col)
                          return (
                            <span
                              key={c}
                              title={hex}
                              className="size-3 rounded-full border border-white/20"
                              style={{ backgroundColor: hex }}
                            />
                          )
                        })}
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-2 shrink-0">
                    <Button size="sm" onClick={() => onApplyProfile(idx)}>
                      <Check className="size-3.5" />
                      APPLY
                    </Button>
                    <Button
                      size="sm"
                      variant="destructive"
                      onClick={() => onDeleteProfile(idx)}
                    >
                      <Trash2 className="size-3.5" />
                      DELETE
                    </Button>
                  </div>
                </CardContent>
              </Card>
            )
          })
        )}
      </div>
    </div>
  )
}
