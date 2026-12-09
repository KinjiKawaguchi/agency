import { OrgChip } from './OrgChip'
import './orgChip.css'

export interface OrgOption {
  id: string
  label: string
}

interface OrgFilterProps {
  /** The orgs the screen can show; with one there is nothing to choose, and nothing is drawn. */
  orgs: readonly OrgOption[]
  /** The orgs chosen for every screen (`useOrgChoice`): none is every org. */
  chosen: readonly string[]
  /** What the chips are called, for a screen reader. */
  label: string
  /** The orgs chosen after the tap; none goes back to every org. */
  onChoose: (orgs: readonly string[]) => void
  className?: string
}

const toggled = (list: readonly string[], value: string): string[] => (list.includes(value) ? list.filter((one) => one !== value) : [...list, value])

/** The orgs of a screen as the chips of the inbox's place filter: any number may be pressed, and none pressed shows every org. */
export function OrgFilter({ orgs, chosen, label, onChoose, className }: OrgFilterProps) {
  if (orgs.length < 2) return null
  return (
    <div className={className === undefined ? 'org-filter' : `org-filter ${className}`} role="group" aria-label={label}>
      {orgs.map((org) => (
        <OrgChip key={org.id} isOrg isPressed={chosen.includes(org.id)} onToggle={() => onChoose(toggled(chosen, org.id))}>
          {org.label}
        </OrgChip>
      ))}
    </div>
  )
}
