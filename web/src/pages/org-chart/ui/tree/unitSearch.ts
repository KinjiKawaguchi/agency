import type { ChartMember, OrgChart } from '@/api/clientApi'
import { foldText, wordsOf } from '@/shared/textMatch'
import type { UnitTree } from '../../model/unitModel'

/** The most matches listed; the rest are counted. */
export const MOST_HITS = 30

/** A match of a search of the tree: a unit, or a member in the unit they sit in, with the names of the units above, from the top one, which tell two of the same name apart. */
export type UnitHit =
  | { kind: 'unit'; id: string; label: string; path: readonly string[] }
  | { kind: 'member'; member: ChartMember; unit: string | undefined; label: string; path: readonly string[] }

const idOf = (hit: UnitHit): string => (hit.kind === 'unit' ? hit.id : hit.member.id)

/**
 * The units and then the members a search finds. Every word typed is in the name, the id or the units above, and at least one is in the name or the id: a unit's name alone
 * does not list all that is under it, while a name and a unit together find the one of that name there. Names that start with the first word come first, else the chart's order is kept.
 */
export function searchTree(chart: OrgChart, tree: UnitTree, query: string): UnitHit[] {
  const words = wordsOf(query)
  const first = words[0]
  if (first === undefined) return []
  const isFound = (hit: UnitHit): boolean => {
    const own = foldText(`${hit.label} ${idOf(hit)}`)
    const around = foldText(hit.path.join(' '))
    return words.some((word) => own.includes(word)) && words.every((word) => own.includes(word) || around.includes(word))
  }
  const isStart = (hit: UnitHit): boolean => foldText(hit.label).startsWith(first)
  const foundIn = (all: UnitHit[]): UnitHit[] => {
    const hits = all.filter(isFound)
    return [...hits.filter(isStart), ...hits.filter((hit) => !isStart(hit))]
  }
  const namesTo = (unit: string): string[] => tree.pathOf(unit).map((one) => one.label)
  const units = chart.units.map((unit): UnitHit => ({ kind: 'unit', id: unit.id, label: unit.label, path: namesTo(unit.id).slice(0, -1) }))
  const members = chart.members.map((member): UnitHit => ({ kind: 'member', member, unit: member.unit, label: member.label, path: member.unit === undefined ? [] : namesTo(member.unit) }))
  return [...foundIn(units), ...foundIn(members)]
}

/** The units that are open when a match is a row of the tree: the ones above a unit, and for a member the one they sit in too. */
export function unitsAbove(tree: UnitTree, hit: UnitHit): readonly string[] {
  if (hit.kind === 'unit') return tree.pathOf(hit.id).slice(0, -1).map((unit) => unit.id)
  return hit.unit === undefined ? [] : tree.pathOf(hit.unit).map((unit) => unit.id)
}
