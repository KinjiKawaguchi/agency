import { useId, type ReactNode } from 'react'
import { Switch } from './switch'

interface SwitchRowProps {
  /** What is on or off, as a noun or a verb that is true while it is on: "Voice input". */
  label: string
  /** What happens as it stands now. */
  note?: ReactNode
  checked: boolean
  /** It takes effect at once: a switch never waits for a button that saves. */
  onChange: (checked: boolean) => void
  disabled?: boolean
}

/** One thing that is on or off: its words at the left, which can be pressed too, and the switch at the right. */
export function SwitchRow({ label, note, checked, onChange, disabled }: SwitchRowProps) {
  const id = useId()
  return (
    <div data-slot="switch-row" className="flex items-center gap-4 py-2.5 first:pt-0">
      <div className="min-w-0 flex-1">
        <label htmlFor={id} className="block py-0.5 font-semibold">
          {label}
        </label>
        {note === undefined ? null : (
          <div id={`${id}-note`} className="text-sm text-muted-foreground">
            {note}
          </div>
        )}
      </div>
      <Switch id={id} checked={checked} onCheckedChange={(next) => onChange(next)} disabled={disabled} aria-describedby={note === undefined ? undefined : `${id}-note`} />
    </div>
  )
}
