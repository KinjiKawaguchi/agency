import { useState } from 'react'
import type { Me } from '@/api/clientApi'
import { useOrgScope, type OrgScope } from '@/shared/useOrgScope'

interface ShownOrgs extends Pick<OrgScope, 'options' | 'pressed' | 'choose' | 'labelOf'> {
  isShown: (org: string) => boolean
}

/**
 * The orgs of the page (`waiting`: those where somebody waits). The filter and the choice are the members' own, but what is on the page changes only by a press on the filter: were the choice looked
 * at again when somebody of another org comes, their card could take the place of the one whose code is being compared, with its buttons. So a choice made before narrows the page once, when it
 * opens, and only where it leaves somebody of now out. A filter that was not there then does not come over the cards either, and whoever comes is shown under them.
 */
export function useShownOrgs(me: Me | undefined, waiting: readonly string[], named: string | undefined): ShownOrgs {
  const scope = useOrgScope(me, 'members', waiting, named)
  const [hasFilter] = useState(waiting.length > 1)
  const [pressed, setPressed] = useState<readonly string[]>(() => {
    const chosen = waiting.filter((org) => scope.pressed.includes(org))
    return chosen.length < waiting.length ? chosen : []
  })
  return {
    options: hasFilter ? scope.options : [],
    pressed,
    choose: (orgs) => {
      setPressed(orgs)
      scope.choose(orgs)
    },
    isShown: (org) => pressed.length === 0 || pressed.includes(org),
    labelOf: scope.labelOf,
  }
}
