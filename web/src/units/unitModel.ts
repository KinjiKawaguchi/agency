import type { OrgChart } from '../api/clientApi'

type ChartUnit = OrgChart['units'][number]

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
  /** The units from the top one down to this one, itself last; empty for a unit the chart does not have. */
  pathOf: (id: string) => readonly ChartUnit[]
}

export function treeOf(chart: Pick<OrgChart, 'units'>): UnitTree {
  const units = new Map(chart.units.map((unit) => [unit.id, unit]))
  const children = new Map<string, string[]>()
  const roots: string[] = []
  for (const unit of chart.units) {
    // A unit whose parent the chart does not have is a top unit: it is never hidden for want of a parent.
    if (unit.parent === undefined || !units.has(unit.parent)) roots.push(unit.id)
    else children.set(unit.parent, [...(children.get(unit.parent) ?? []), unit.id])
  }
  return {
    units,
    roots,
    childrenOf: (id) => children.get(id) ?? [],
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
  | { kind: 'more'; parent: string; depth: number; rest: number }

/**
 * The rows of the whole tree, as deep as the org is: a unit, then its children if it is open. Of many children the first `limit` show (`PAGE` by
 * default, more once asked for), then a row that says how many are left. A unit that is in no unit's way down from a top unit (a cycle) is not drawn.
 */
export function rowsOf(tree: UnitTree, folded: ReadonlySet<string>, limits: Readonly<Record<string, number>>): Row[] {
  const rows: Row[] = []
  const walk = (id: string, depth: number, way: ReadonlySet<string>): void => {
    if (way.has(id)) return
    const kids = tree.childrenOf(id)
    const isOpen = !folded.has(id)
    rows.push({ kind: 'unit', id, depth, hasChildren: kids.length > 0, isOpen })
    if (!isOpen) return
    const limit = limits[id] ?? PAGE
    const next = new Set(way).add(id)
    for (const kid of kids.slice(0, limit)) walk(kid, depth + 1, next)
    if (kids.length > limit) rows.push({ kind: 'more', parent: id, depth: depth + 1, rest: kids.length - limit })
  }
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

/** The first row that has not scrolled out above `edge` (the bottom of the stack): its index, or none when every row has. */
export function firstVisible(bottoms: readonly number[], edge: number): number | undefined {
  // The rows are in order down the page, so their bottoms rise; a binary search finds the first below the edge.
  let low = 0
  let high = bottoms.length
  while (low < high) {
    const middle = (low + high) >> 1
    if ((bottoms[middle] ?? Number.POSITIVE_INFINITY) > edge) high = middle
    else low = middle + 1
  }
  return low < bottoms.length ? low : undefined
}
