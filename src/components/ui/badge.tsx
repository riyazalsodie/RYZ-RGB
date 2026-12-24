import * as React from 'react'
import { cva, type VariantProps } from 'class-variance-authority'
import { cn } from '@/lib/utils'

const badgeVariants = cva(
  'inline-flex items-center justify-center gap-1.5 rounded-md border px-2 py-0.5 text-[10px] font-medium tracking-wide whitespace-nowrap shrink-0 transition-colors',
  {
    variants: {
      variant: {
        default: 'border-emerald-500/35 bg-emerald-500/15 text-emerald-300',
        secondary: 'border-border bg-secondary/80 text-muted-foreground',
        destructive: 'border-red-500/35 bg-red-500/15 text-red-300',
        warning: 'border-amber-500/35 bg-amber-500/15 text-amber-300',
        info: 'border-sky-500/35 bg-sky-500/15 text-sky-300',
        outline: 'border-border text-foreground',
      },
    },
    defaultVariants: {
      variant: 'default',
    },
  },
)

export interface BadgeProps
  extends React.ComponentProps<'span'>,
    VariantProps<typeof badgeVariants> {}

function Badge({ className, variant, ...props }: BadgeProps) {
  return <span data-slot="badge" className={cn(badgeVariants({ variant }), className)} {...props} />
}

export { Badge, badgeVariants }
