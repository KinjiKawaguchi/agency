import type { OrgChart } from '../api/clientApi'
import { areaOfUnit, buildAreas, type Card } from './areas'

type ChartUnit = OrgChart['units'][number]
type ChartSeat = NonNullable<OrgChart['seats']>[number]

/** How many children of a unit show before "show more", and how many each "show more" adds. */
export const PAGE = 20

/** How many of the units above the row being read stay on top of the list; the ones above them are only counted. */
export const STACKED = 3

/** The units of an org as a tree: each unit, its children in the order of the definition, and the way from a top unit down to it. */
export interface UnitTree {
  units: ReadonlyMap<string, ChartUnit>
  /** The units that have no parent, in the order of the definition. */
  roots: readonly string[]
  childrenOf: (id: string) => readonly string[]
  /** The people and agents drawn in a unit, its head first (a head of several units is drawn in each); the ones the org put in no unit for `undefined`. */
  peopleOf: (unit: string | undefined) => readonly Card[]
  /** The seats placed in a unit, in the order the node gave; the ones placed in no unit for `undefined`. None where the node does not say the seats. */
  seatsOf: (unit: string | undefined) => readonly ChartSeat[]
  /** The units from the top one down to this one, itself last; empty for a unit the chart does not have. */
  pathOf: (id: string) => readonly ChartUnit[]
}

/** The ids of the teams that run in `unit` and in every unit under it, in the order the definition gives the units (the unit first, then its children, deep first). */
export function teamsOfUnit(tree: UnitTree, unit: string): readonly string[] {
  const teams: string[] = []
  const seen = new Set<string>()
  const walk = (id: string): void => {
    // A unit is walked once: a cycle in a chart that is not well formed does not loop.
    if (seen.has(id)) return
    seen.add(id)
    if (tree.units.get(id)?.team !== undefined) teams.push(id)
    for (const child of tree.childrenOf(id)) walk(child)
  }
  walk(unit)
  return teams
}

export function treeOf(chart: OrgChart): UnitTree {
  const areas = buildAreas(chart)
  const units = new Map(chart.units.map((unit) => [unit.id, unit]))
  const children = new Map<string, string[]>()
  const roots: string[] = []
  for (const unit of chart.units) {
    // A unit whose parent the chart does not have is a top unit: it is never hidden for want of a parent.
    if (unit.parent === undefined || !units.has(unit.parent)) roots.push(unit.id)
    // stand-in-ok(optional): the children of a unit of a chart that has come; a unit with none is not in the map.
    else children.set(unit.parent, [...(children.get(unit.parent) ?? []), unit.id])
  }
  const seats = new Map<string | undefined, ChartSeat[]>()
  // stand-in-ok(optional): a node that gives no seats to this reader leaves them out; none is drawn and none is counted.
  for (const seat of chart.seats ?? []) seats.set(seat.unit, [...(seats.get(seat.unit) ?? []), seat])
  return {
    units,
    roots,
    // stand-in-ok(optional): a unit of a chart that has come that has no children.
    childrenOf: (id) => children.get(id) ?? [],
    // stand-in-ok(optional): the people of a unit of a chart that has come; one that holds none has no cards.
    peopleOf: (unit) => (unit === undefined ? areas.root.cards : (areaOfUnit(areas, unit)?.cards ?? [])),
    // stand-in-ok(optional): a place of a chart that has come that holds no seat.
    seatsOf: (unit) => seats.get(unit) ?? [],
    pathOf: (id) => {
      const path: ChartUnit[] = []
      const seen = new Set<string>()
      for (let unit = units.get(id); unit !== undefined && !seen.has(unit.id); unit = unit.parent === undefined ? undefined : units.get(unit.parent)) {
        seen.add(unit.id)
        path.unshift(unit)
      }
      return path
    },
  }
}

/** A row of the list: a unit, or the button that shows more of the children of one. */
export type Row =
  | { kind: 'unit'; id: string; depth: number; hasChildren: boolean; isOpen: boolean }
  | { kind: 'person'; card: Card; unit: string | undefined; depth: number }
  | { kind: 'seat'; seat: ChartSeat; unit: string | undefined; depth: number }
  | { kind: 'more'; parent: string; depth: number; rest: number }

/**
 * The rows of the whole tree, as deep as the org is: a unit, then its people and agents (the head first), its seats and its children if it is open. Of many children the first `limit` show
 * (`PAGE` by default, more once asked for), then a row that says how many are left. A unit that is in no unit's way down from a top unit (a cycle) is not drawn.
 */
export function rowsOf(tree: UnitTree, folded: ReadonlySet<string>, limits: Readonly<Record<string, number>>): Row[] {
  const rows: Row[] = []
  const walk = (id: string, depth: number, way: ReadonlySet<string>): void => {
    if (way.has(id)) return
    const kids = tree.childrenOf(id)
    const people = tree.peopleOf(id)
    const seats = tree.seatsOf(id)
    const isOpen = !folded.has(id)
    rows.push({ kind: 'unit', id, depth, hasChildren: kids.length > 0 || people.length > 0 || seats.length > 0, isOpen })
    if (!isOpen) return
    for (const card of people) rows.push({ kind: 'person', card, unit: id, depth: depth + 1 })
    for (const seat of seats) rows.push({ kind: 'seat', seat, unit: id, depth: depth + 1 })
    const limit = limits[id] ?? PAGE
    const next = new Set(way).add(id)
    for (const kid of kids.slice(0, limit)) walk(kid, depth + 1, next)
    if (kids.length > limit) rows.push({ kind: 'more', parent: id, depth: depth + 1, rest: kids.length - limit })
  }
  for (const card of tree.peopleOf(undefined)) rows.push({ kind: 'person', card, unit: undefined, depth: 0 })
  for (const seat of tree.seatsOf(undefined)) rows.push({ kind: 'seat', seat, unit: undefined, depth: 0 })
  for (const root of tree.roots) walk(root, 0, new Set())
  return rows
}

/** How far the tree slides left when the row being read is at this depth, so that it stays near the left edge: one level less than its depth. */
export const shiftOf = (depth: number, indent: number): number => Math.max(0, depth - 1) * indent

/** What stands on top of the list for the row being read: its ancestors, the last `STACKED` of them, and how many above those are not shown. */
export function stackOf(path: readonly ChartUnit[]): { hidden: number; shown: readonly ChartUnit[]; hiddenUpTo: ChartUnit | undefined } {
  const hidden = Math.max(0, path.length - STACKED)
  return { hidden, shown: path.slice(hidden), hiddenUpTo: hidden > 0 ? path[hidden - 1] : undefined }
}

/**
 * The first of `count` rows that has not scrolled out under the stack, which is of its own ancestors and so as tall as `stackOf(index)` says: its index, or
 * none when every row has. `bottomOf` is asked only for the rows that are probed, since measuring a row costs a layout.
 */
export function firstVisible(count: number, bottomOf: (index: number) => number, edgeOf: (index: number) => number): number | undefined {
  // The rows are in order down the page, so their bottoms rise: a binary search finds the first with any room below the top...
  let low = 0
  let high = count
  while (low < high) {
    const middle = (low + high) >> 1
    if (bottomOf(middle) > 0) high = middle
    else low = middle + 1
  }
  // ...and from there the first that is clear of its own stack, which is within a few rows, since a stack is a few lines tall.
  for (let index = low; index < count; index += 1) if (bottomOf(index) > edgeOf(index)) return index
  return undefined
}

/** How far each level steps to the right, in pixels. */
export const INDENT = 16
