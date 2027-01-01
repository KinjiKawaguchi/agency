import { ToggleGroup, ToggleGroupItem } from './ui/toggle-group'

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

/** The orgs of a screen side by side: any number may be pressed, and none pressed shows every org. */
export function OrgFilter({ orgs, chosen, label, onChoose }: OrgFilterProps) {
  if (orgs.length < 2) return null
  return (
    <ToggleGroup multiple variant="outline" className="my-3 flex-wrap" aria-label={label} value={chosen} onValueChange={onChoose}>
      {orgs.map((org) => (
        <ToggleGroupItem key={org.id} value={org.id}>{org.label}</ToggleGroupItem>
      ))}
    </ToggleGroup>
  )
}
