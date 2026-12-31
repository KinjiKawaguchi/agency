import type { ChartMember, OrgChart } from '@/api/clientApi'
import { foldText, wordsOf } from '@/shared/textMatch'
import type { Narrowed, UnitTree } from '../../model/unitModel'

/** A match of a search of the tree: a unit, or a member or a seat in the unit it is in, with the names of the units above, from the top one, which tell two of the same name apart. */
export type UnitHit =
  | { kind: 'unit'; id: string; label: string; path: readonly string[] }
  | { kind: 'member'; member: ChartMember; unit: string | undefined; label: string; path: readonly string[] }
  | { kind: 'seat'; id: string; unit: string | undefined; label: string; path: readonly string[] }

const idOf = (hit: UnitHit): string => (hit.kind === 'member' ? hit.member.id : hit.id)

/**
 * The units, then the members and then the seats a search finds. Every word typed is in the name, the id or the units above, and at least one is in the name or the id: a unit's name alone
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
  // stand-in-ok(optional): a node that gives no seats to this reader leaves them out; none is found.
  const seats = (chart.seats ?? []).map((seat): UnitHit => ({ kind: 'seat', id: seat.id, unit: seat.unit, label: seat.label, path: seat.unit === undefined ? [] : namesTo(seat.unit) }))
  return [...foundIn(units), ...foundIn(members), ...foundIn(seats)]
}

/** The units that are open when a match is a row of the tree: the ones above a unit, and for a member or a seat the one it is in too. */
export function unitsAbove(tree: UnitTree, hit: UnitHit): readonly string[] {
  if (hit.kind === 'unit') return tree.pathOf(hit.id).slice(0, -1).map((unit) => unit.id)
  return hit.unit === undefined ? [] : tree.pathOf(hit.unit).map((unit) => unit.id)
}

/** What the matches of a search leave of the tree: a unit found by its own name whole, and the way to everything found. */
export function narrowTree(tree: UnitTree, hits: readonly UnitHit[]): Narrowed {
  const whole = hits.flatMap((hit) => (hit.kind === 'unit' ? [hit.id] : []))
  const on = hits.flatMap((hit) => [...unitsAbove(tree, hit), ...(hit.kind === 'unit' ? [hit.id] : [])])
  return {
    whole: new Set(whole),
    on: new Set(on),
    people: new Set(hits.flatMap((hit) => (hit.kind === 'member' ? [hit.member.id] : []))),
    seats: new Set(hits.flatMap((hit) => (hit.kind === 'seat' ? [hit.id] : []))),
  }
}

/** Whether every word typed is in a name. */
export const isFoundByName = (name: string, query: string): boolean => wordsOf(query).every((word) => foldText(name).includes(word))

/** The whole of an organization, as what a search leaves of it. */
export function everythingIn(chart: OrgChart): Narrowed {
  const units = new Set(chart.units.map((unit) => unit.id))
  // stand-in-ok(optional): a node that gives no seats to this reader leaves them out; none is drawn.
  return { whole: units, on: units, people: new Set(chart.members.map((one) => one.id)), seats: new Set((chart.seats ?? []).map((seat) => seat.id)) }
}
