import { useState } from 'react'
import type { ShownAgent } from '@/api/conversationAnswers'
import { agentsIn, choicesInForce } from './agentFilter'
import { orgKey, type Choice, type PlaceOf } from './place'
import { useTalkOrgs } from './useTalkOrgs'

/**
 * What the list is kept to: the orgs, whose choice is kept for this screen, and the units and agents, chosen while it is open. Together they are one choice of the filter's tree, and
 * an agent is listed when any of them takes it in.
 */
export function useKeptTo(agents: readonly ShownAgent[], placeOf: PlaceOf) {
  const { orgs, orgChoice, markOf } = useTalkOrgs()
  // stand-in-ok(device): the units and agents chosen while the list is open
  const [picked, setPicked] = useState<readonly Choice[]>([])
  const orgPicks = orgs.filter((org) => orgChoice.chosen.includes(org.id)).map((org): Choice => ({ key: orgKey(org.id), name: org.label, kind: 'org' }))
  const chosen = [...orgPicks, ...choicesInForce(picked, agents, placeOf)]
  const choose = (next: readonly Choice[]): void => {
    const keys = new Set(next.map((choice) => choice.key))
    const ids = orgs.filter((org) => keys.has(orgKey(org.id))).map((org) => org.id)
    if (ids.length !== orgPicks.length || orgPicks.some((choice) => !keys.has(choice.key))) orgChoice.choose(ids)
    setPicked(next.filter((choice) => choice.kind !== 'org'))
  }
  return { orgs, markOf, chosen, choose, keptTo: (list: readonly ShownAgent[]) => agentsIn(list, chosen, placeOf) }
}
