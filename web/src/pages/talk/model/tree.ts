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

const keysUnder = (node: Node): readonly string[] => [node.key, ...node.under.flatMap(keysUnder)]
const choiceOf = ({ key, name, kind }: Node): Choice => ({ key, name, kind })

export type Stand = 'all' | 'some' | 'none'

/** How much of a line the choices take in: all of it where it is chosen itself or all under it is. */
export function standOf(node: Node, chosen: ReadonlySet<string>): Stand {
  if (chosen.has(node.key)) return 'all'
  const stands = node.under.map((one) => standOf(one, chosen))
  if (stands.every((one) => one === 'none')) return 'none'
  return stands.every((one) => one === 'all') ? 'all' : 'some'
}

const without = (chosen: readonly Choice[], node: Node): readonly Choice[] => {
  const keys = new Set(keysUnder(node))
  return chosen.filter((choice) => !keys.has(choice.key))
}

/** A line taken in: it stands for all under it. */
export const taking = (chosen: readonly Choice[], node: Node): readonly Choice[] => [...without(chosen, node), choiceOf(node)]

/** A line taken out. Where a line over it was chosen, the rest of that one stays chosen. `top` holds the line. */
export function leavingOut(chosen: readonly Choice[], top: readonly Node[], node: Node): readonly Choice[] {
  const holding = top.find((one) => keysUnder(one).includes(node.key))
  if (holding === undefined) return chosen
  if (holding.key === node.key) return without(chosen, node)
  const isWhole = chosen.some((choice) => choice.key === holding.key)
  const opened = isWhole ? [...chosen.filter((choice) => choice.key !== holding.key), ...holding.under.map(choiceOf)] : chosen
  return leavingOut(opened, holding.under, node)
}
