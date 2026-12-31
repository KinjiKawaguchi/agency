import type { ChartMember, OrgChart } from '@/api/clientApi'
import { wayTo } from '@/api/chartWay'

/** The most names of one way. A longer one keeps the first and the last two, and says how many stand between them. */
const MOST_NAMES = 4

/** What they are at the end of a branch: whether it is the place they sit in or one they head besides, where they have several, and whether they head it. */
export interface Post {
  place: 'main' | 'also' | undefined
  isHead: boolean
}

/** A row of the branch of the org that someone stands on: a level, the levels left out between two others, or the place they stand in themselves. */
export interface PlaceRow {
  key: string
  depth: number
  /** The rows between this one and the one its line comes from. */
  up: number
  /** The name of a level; none for the levels left out and for themselves. */
  name?: string
  /** The names of the levels left out here. */
  left?: readonly string[]
  /** They themselves, under the level they are in. */
  post?: Post
  /** Who else sits in this level or heads it, where they are in it themselves. */
  mates: readonly ChartMember[]
}

interface Step {
  key: string
  name?: string
  left?: readonly string[]
}
interface Branch {
  way: readonly Step[]
  post: Post
  mates: readonly ChartMember[]
}

/** The branches as one tree, from the top down: what they share stands once. `before` is how many rows stand between the level above and these. */
function rowsOf(branches: readonly Branch[], depth: number, before: number): readonly PlaceRow[] {
  const keys = [...new Set(branches.flatMap(({ way }) => way.slice(0, 1).map((step) => step.key)))]
  return keys.reduce<{ rows: readonly PlaceRow[]; last: number }>(
    ({ rows, last }, key) => {
      const here = branches.filter(({ way }) => way[0]?.key === key)
      const inside = here.map((branch) => ({ ...branch, way: branch.way.slice(1) }))
      const ends = inside.filter(({ way }) => way.length === 0)
      const level: PlaceRow = { ...(here[0]?.way[0] as Step), depth, up: last < 0 ? before : rows.length - last - 1, mates: ends.flatMap(({ mates }) => mates) }
      const posts = ends.map(({ post }): PlaceRow => ({ key: `${key}/`, depth: depth + 1, up: 0, mates: [], post }))
      const under = rowsOf(inside.filter(({ way }) => way.length > 0), depth + 1, posts.length)
      return { rows: [...rows, level, ...posts, ...under], last: rows.length }
    },
    { rows: [], last: -1 },
  ).rows
}

/** The middle of a long way as one step. One level alone is not folded: it would save nothing. */
function folded(way: readonly Step[]): readonly Step[] {
  if (way.length <= MOST_NAMES) return way
  const left = way.slice(1, -2)
  return [...way.slice(0, 1), { key: '/left', left: left.flatMap(({ name }) => (name === undefined ? [] : [name])) }, ...way.slice(-2)]
}

/**
 * The branch of the org chart a member stands on, from the top down, with who else is there; one who heads other units too stands on each of their branches. `isWhole` leaves no level
 * out. Nothing where the chart does not say where they are.
 */
export function placeRowsOf(chart: Pick<OrgChart, 'label' | 'head' | 'units' | 'members'>, member: ChartMember, isWhole: boolean): readonly PlaceRow[] {
  const also = member.heads.filter((unit) => unit !== member.unit)
  const branchOf = (unit: string | undefined, place: Post['place']): Branch[] => {
    const way = unit === undefined ? [] : wayTo(chart, unit)
    if (way === undefined) return []
    const head = unit === undefined ? chart.head : way.at(-1)?.head
    const mates = unit === undefined ? [] : chart.members.filter((one) => one.id !== member.id && (one.unit === unit || one.id === head))
    const steps: readonly Step[] = [{ key: '/', name: chart.label }, ...way.map(({ id, label }) => ({ key: id, name: label }))]
    // Several branches are one tree, whose levels have to stand where they part.
    return [{ way: isWhole || also.length > 0 ? steps : folded(steps), post: { place, isHead: head === member.id }, mates }]
  }
  const isSeveral = also.length > 0
  return rowsOf([...branchOf(member.unit, isSeveral ? 'main' : undefined), ...also.flatMap((unit) => branchOf(unit, 'also'))], 0, 0)
}
