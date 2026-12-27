import { useId, type ReactNode } from 'react'
import { Item, ItemActions, ItemContent, ItemDescription, ItemTitle } from './item'
import { Label } from './label'
import { Switch } from './switch'

interface SwitchRowProps {
  /** What is on or off, as a noun or a verb that is true while it is on: "Voice input". */
  label: string
  /** Its ⓘ, where the name alone does not say what it does. */
  info?: ReactNode
  /** What happens as it stands now. */
  note?: ReactNode
  checked: boolean
  /** It takes effect at once: a switch never waits for a button that saves. */
  onChange: (checked: boolean) => void
  disabled?: boolean
}

/** One thing that is on or off: its words at the left and the switch at the right. A press anywhere on the line turns it. */
export function SwitchRow({ label, info, note, checked, onChange, disabled }: SwitchRowProps) {
  const id = useId()
  return (
    <Item>
      <ItemContent>
        <ItemTitle>
          <Label htmlFor={id} className={disabled ? 'leading-normal font-medium' : 'leading-normal font-medium after:absolute after:inset-0 after:cursor-pointer'}>
            {label}
          </Label>
          {info}
        </ItemTitle>
        {note === undefined ? null : <ItemDescription id={`${id}-note`}>{note}</ItemDescription>}
      </ItemContent>
      <ItemActions>
        <Switch id={id} checked={checked} onCheckedChange={(next) => onChange(next)} disabled={disabled} aria-describedby={note === undefined ? undefined : `${id}-note`} />
      </ItemActions>
    </Item>
  )
}
