import { Toggle } from './ui/toggle'

export interface OrgOption {
  id: string
  label: string
}

interface OrgFilterProps {
  /** The orgs the screen can show; with one there is nothing to choose, and nothing is drawn. */
  orgs: readonly OrgOption[]
  /** The orgs chosen on this screen (`useOrgChoice`): none is every org. */
  chosen: readonly string[]
  /** What the chips are called, for a screen reader. */
  label: string
  /** The orgs chosen after the tap; none goes back to every org. */
  onChoose: (orgs: readonly string[]) => void
  className?: string
}

const toggled = (list: readonly string[], value: string): string[] => (list.includes(value) ? list.filter((one) => one !== value) : [...list, value])

/** The orgs of a screen , each to be pressed: any number may be pressed, and none pressed shows every org. */
export function OrgFilter({ orgs, chosen, label, onChoose, className }: OrgFilterProps) {
  if (orgs.length < 2) return null
  return (
    <div className={`my-3 flex flex-wrap gap-2${className === undefined ? '' : ` ${className}`}`} role="group" aria-label={label}>
      {orgs.map((org) => (
        <Toggle key={org.id} variant="outline" pressed={chosen.includes(org.id)} onPressedChange={() => onChoose(toggled(chosen, org.id))}>
          {org.label}
        </Toggle>
      ))}
    </div>
  )
}
