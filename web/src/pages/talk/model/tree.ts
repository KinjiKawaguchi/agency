import { selectionFor } from '@/shared/ui/pick-tree-selection'
import type { ShownAgent } from '@/api/conversationAnswers'
import { agentKey, orgKey, unitKey, type Choice, type PlaceOf } from '@/features/conversation-list'

/** One line of the filter's tree: an org, a unit or an agent, with the lines under it. */
export interface Node extends Choice {
  /** The units that hold nothing but this one, from the top: they share its line. */
  above: readonly string[]
  under: readonly Node[]
}

interface Spot {
  way: readonly Choice[]
  agent: ShownAgent
}

/** The agents right here first, then what is under each unit, in the order the agents first show them. */
function under(spots: readonly Spot[], depth: number): readonly Node[] {
  const here = spots.filter((spot) => spot.way.length === depth)
  const stops = new Map(spots.flatMap((spot) => spot.way.slice(depth, depth + 1)).map((stop) => [stop.key, stop]))
  return [
    ...here.map(({ agent }): Node => ({ key: agentKey(agent), name: agent.label, kind: 'agent', above: [], under: [] })),
    ...[...stops.values()].map((stop) => lineOf(stop, spots.filter((spot) => spot.way[depth]?.key === stop.key), depth)),
  ]
}

function lineOf(stop: Choice, spots: readonly Spot[], depth: number): Node {
  const below = under(spots, depth + 1)
  const [only] = below
  // A unit that holds nothing but one unit is joined to that one's line. An org's line stands by itself.
  if (stop.kind === 'unit' && below.length === 1 && only !== undefined && only.kind === 'unit') return { ...only, above: [stop.name, ...only.above] }
  return { ...stop, above: [], under: below }
}

/** The units and agents of the list as one tree. The org is said only to one who belongs to more than one. */
export function treeOf(agents: readonly ShownAgent[], placeOf: PlaceOf, orgs: readonly { id: string; label: string }[]): readonly Node[] {
  const spots = agents.map((agent): Spot => {
    const org: readonly Choice[] = orgs.length > 1 ? [{ key: orgKey(agent.org), name: orgs.find((one) => one.id === agent.org)?.label ?? agent.org, kind: 'org' }] : []
    const units = [...(placeOf(agent).above ?? [] /* stand-in-ok(optional): where the chart names no unit above the team, the team stands under the org */), { id: agent.team, label: agent.teamLabel }]
    return { agent, way: [...org, ...units.map((unit): Choice => ({ key: unitKey(agent.org, unit.id), name: unit.label, kind: 'unit' }))] }
  })
  return under(spots, 0)
}

export { standOf, type Stand } from '@/shared/ui/pick-tree-selection'
export const { taking, leavingOut } = selectionFor<Choice, Node>(({ key, name, kind }) => ({ key, name, kind }))
