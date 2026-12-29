import type { OrgChart } from '@/api/clientApi'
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

/** Those who sit in a unit and in every unit under it, each where they sit (a head drawn in another unit is not counted there). */
export function peopleUnder(tree: UnitTree, unit: string): readonly Card[] {
  const cards: Card[] = []
  const seen = new Set<string>()
  const walk = (id: string): void => {
    // A unit is walked once: a cycle in a chart that is not well formed does not loop.
    if (seen.has(id)) return
    seen.add(id)
    cards.push(...tree.peopleOf(id).filter((card) => !card.isCopy))
    for (const child of tree.childrenOf(id)) walk(child)
  }
  walk(unit)
  return cards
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

/** What a search leaves of a tree. */
export interface Narrowed {
  /** The units found by their own name, which show all they hold. */
  whole: ReadonlySet<string>
  /** The units that are drawn: those found, and the ones above all that was found. */
  on: ReadonlySet<string>
  /** The members and the seats found, by id. */
  people: ReadonlySet<string>
  seats: ReadonlySet<string>
}

/** What is open beside a tree: the unit, and the member or the seat whose page it is. */
export interface OpenBeside {
  unit: string | undefined
  person: string | undefined
  seat: string | undefined
}

/**
 * The unit a tree shows alone, of the one asked for: only while what is open beside the tree is under it, so that what is open is always on it. What is opened elsewhere
 * brings the whole org back.
 */
export function rootOf(tree: UnitTree, only: string | undefined, open: OpenBeside): string | undefined {
  if (only === undefined || !tree.units.has(only)) return undefined
  const isUnder = (unit: string | undefined): boolean => unit !== undefined && tree.pathOf(unit).some((one) => one.id === only)
  const under = (): readonly string[] => [...tree.units.keys()].filter(isUnder)
  if (open.person !== undefined) return under().some((unit) => tree.peopleOf(unit).some((card) => card.member.id === open.person)) ? only : undefined
  if (open.seat !== undefined) return under().some((unit) => tree.seatsOf(unit).some((seat) => seat.id === open.seat)) ? only : undefined
  return open.unit === undefined || isUnder(open.unit) ? only : undefined
}

/**
 * The rows of the whole tree, as deep as the org is: a unit, then its people and agents (the head first), its seats and its children if it is open. Of many children the first `limit` show
 * (`PAGE` by default, more once asked for), then a row that says how many are left. A unit that is in no unit's way down from a top unit (a cycle) is not drawn.
 * While a search has `narrowed` the tree, only what it left is drawn, all of it open: what was folded stays folded for afterwards.
 * With a `root`, the tree is of that unit alone, at the left edge.
 */
export function rowsOf(tree: UnitTree, folded: ReadonlySet<string>, limits: Readonly<Record<string, number>>, narrowed?: Narrowed, root?: string): Row[] {
  const rows: Row[] = []
  const holdings = (unit: string | undefined, depth: number, isAll: boolean): void => {
    for (const card of tree.peopleOf(unit)) if (isAll || narrowed?.people.has(card.member.id) === true) rows.push({ kind: 'person', card, unit, depth })
    for (const seat of tree.seatsOf(unit)) if (isAll || narrowed?.seats.has(seat.id) === true) rows.push({ kind: 'seat', seat, unit, depth })
  }
  const walk = (id: string, depth: number, way: ReadonlySet<string>, isInWhole: boolean): void => {
    if (way.has(id)) return
    const isAll = narrowed === undefined || isInWhole || narrowed.whole.has(id)
    const kids = tree.childrenOf(id)
    const isOpen = narrowed !== undefined || !folded.has(id)
    rows.push({ kind: 'unit', id, depth, hasChildren: kids.length > 0 || tree.peopleOf(id).length > 0 || tree.seatsOf(id).length > 0, isOpen })
    if (!isOpen) return
    holdings(id, depth + 1, isAll)
    const shown = isAll ? kids : kids.filter((kid) => narrowed?.on.has(kid) === true)
    const limit = limits[id] ?? PAGE
    const next = new Set(way).add(id)
    for (const kid of shown.slice(0, limit)) walk(kid, depth + 1, next, narrowed !== undefined && isAll)
    if (shown.length > limit) rows.push({ kind: 'more', parent: id, depth: depth + 1, rest: shown.length - limit })
  }
  // Those in no unit are under none, so a tree of one unit has none of them.
  if (root === undefined) holdings(undefined, 0, narrowed === undefined)
  for (const top of root === undefined ? tree.roots : [root]) if (narrowed === undefined || narrowed.on.has(top)) walk(top, 0, new Set(), false)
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
export const INDENT = 22
