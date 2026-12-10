import { useState } from 'react'
import type { Me } from '../api/clientApi'
import { useOrgChoice, type OrgScreen } from './orgChoice'
import { scopedOrgs } from './orgScope'
import type { OrgOption } from './OrgFilter'

export interface OrgScope {
  /** The orgs to draw, in the screen's order. */
  shown: readonly string[]
  /** What the filter chips take: every readable org, named. */
  options: readonly OrgOption[]
  /** The chips pressed: the org the address names while it stands, else the orgs chosen on this screen; none pressed is every org. */
  pressed: readonly string[]
  /** Chooses these orgs on this screen, and lets go of the org the address named. */
  choose: (orgs: readonly string[]) => void
  /** The name of an org: its id for one `me` does not list. */
  labelOf: (id: string) => string
}

/**
 * The orgs a settings row shows out of the ones its owner can read: all of them by default, those chosen on that row's screen when some are, and the org the address names
 * until the owner chooses. `me` may still be read: until then nothing is chosen.
 */
export function useOrgScope(me: Me | undefined, screen: OrgScreen, readable: readonly string[], address: string | undefined): OrgScope {
  const orgChoice = useOrgChoice(me, screen)
  const [pinned, setPinned] = useState(address)
  const isPinned = pinned !== undefined && readable.includes(pinned)
  const labels = new Map((me?.orgs ?? [] /* stand-in-ok(routing): names for the orgs of the filter; an org with no name here is listed by its id */).map((one) => [one.id, one.label]))
  const labelOf = (id: string): string => labels.get(id) ?? id
  return {
    shown: scopedOrgs(readable, orgChoice.chosen, pinned),
    options: readable.map((id) => ({ id, label: labelOf(id) })),
    pressed: isPinned ? [pinned] : orgChoice.chosen,
    choose: (orgs) => {
      setPinned(undefined)
      orgChoice.choose(orgs)
    },
    labelOf,
  }
}
