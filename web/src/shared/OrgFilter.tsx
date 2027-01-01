import { PlainButton } from './ui/plain-button'
import './orgFilter.css'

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
}

const toggled = (list: readonly string[], value: string): string[] => (list.includes(value) ? list.filter((one) => one !== value) : [...list, value])

/** The orgs of a screen side by side: any number may be pressed, and none pressed shows every org. */
export function OrgFilter({ orgs, chosen, label, onChoose }: OrgFilterProps) {
  if (orgs.length < 2) return null
  return (
    <div className="org-filter" role="group" aria-label={label}>
      {orgs.map((org) => (
        <PlainButton key={org.id} look="outline" className="min-h-9 aria-pressed:border-primary aria-pressed:bg-primary aria-pressed:text-primary-foreground aria-pressed:hover:text-primary-foreground" aria-pressed={chosen.includes(org.id)} onClick={() => onChoose(toggled(chosen, org.id))}>
          {org.label}
        </PlainButton>
      ))}
    </div>
  )
}
