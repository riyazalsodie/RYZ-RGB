import { useState } from 'react'
import { Plus, Trash2 } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Card, CardContent } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { EFFECTS, zoneGradient, type CustomProfile } from '@/types/ryzrgb'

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
  const [name, setName] = useState('')

  const handleSave = () => {
    const trimmed = name.trim()
    if (!trimmed) return
    onSaveProfile(trimmed)
    setName('')
  }

  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between gap-2">
        <h2 className="text-lg font-semibold text-foreground">Presets</h2>
        <span className="text-xs text-muted-foreground">{profiles.length} saved</span>
      </div>

      {/* Save bar */}
      <Card className="rounded-xl border-border/80">
        <CardContent className="p-3.5 flex items-center gap-2.5 flex-wrap sm:flex-nowrap">
          <Input
            value={name}
            onChange={(e) => setName(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') handleSave()
            }}
            placeholder="Name your preset..."
            className="h-9 rounded-lg bg-[#070b09] text-sm"
          />
          <Button
            onClick={handleSave}
            disabled={!name.trim()}
            className="h-9 rounded-lg px-4 shrink-0"
          >
            <Plus className="size-4" />
            Save Current Look
          </Button>
        </CardContent>
      </Card>

      {/* Preset grid */}
      {profiles.length === 0 ? (
        <Card className="rounded-xl border-border/80">
          <CardContent className="py-12 text-center text-sm text-muted-foreground">
            No presets yet. Name your current look above and click Save.
          </CardContent>
        </Card>
      ) : (
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5">
          {profiles.map((prof, idx) => {
            const effName =
              EFFECTS.find((e) => e.id === prof.zone.effect)?.name ?? 'Custom'
            return (
              <Card
                key={`${prof.name}-${idx}`}
                className="rounded-xl border-border/80 overflow-hidden hover:border-emerald-500/45 hover:-translate-y-0.5 hover:shadow-[0_8px_24px_rgba(0,0,0,0.45)] transition-all duration-200 ease-out"
              >
                <div
                  className="h-2.5 w-full"
                  style={{ background: zoneGradient(prof.zone) }}
                />
                <CardContent className="p-4 flex items-center justify-between gap-3">
                  <div className="flex flex-col gap-0.5 min-w-0">
                    <span className="text-[14px] font-semibold text-foreground truncate">
                      {prof.name}
                    </span>
                    <span className="text-xs text-muted-foreground truncate">
                      {effName} •{' '}
                      <span className="font-mono">{prof.zone.brightness}%</span> •{' '}
                      <span className="font-mono">{prof.zone.speed.toFixed(1)}x</span>
                    </span>
                  </div>

                  <div className="flex items-center gap-1.5 shrink-0">
                    <Button
                      size="sm"
                      className="rounded-lg px-3.5"
                      onClick={() => onApplyProfile(idx)}
                    >
                      Apply
                    </Button>
                    <Button
                      size="icon"
                      variant="ghost"
                      title="Delete preset"
                      className="size-8 text-zinc-500 hover:bg-red-500/15 hover:text-red-400"
                      onClick={() => onDeleteProfile(idx)}
                    >
                      <Trash2 className="size-3.5" />
                    </Button>
                  </div>
                </CardContent>
              </Card>
            )
          })}
        </div>
      )}
    </div>
  )
}
