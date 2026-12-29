import type { PersonKind, TeamView, WorkItem } from '@/api/teamview'
import type { ShownPriority, ShownStatus } from '@/api/ticketsAnswers'
import { printable } from '@/shared/printable'
import { shortTitle } from './items'

/** A task in a tree of them, under the one it is a part of. */
export interface LineageNode {
  /** The board's reference, which is one string for one task in every team that lists it. */
  ref: string
  /** The first team whose view gave it. */
  team: string
  title: string
  /** None for one that the board says nothing more of than its title. */
  state: ShownStatus | undefined
  priority: ShownPriority | undefined
  /** The priority is the one of what it is a part of, and not its own. */
  isFromParent: boolean
  /** It is what the tree is about, such as a task of the one whose card it is; the others say what that is a part of. */
  isOwn: boolean
  isBlocked: boolean
  /** Who holds it. The kind is not known for a name that the team does not list. */
  holder: { label: string; kind: PersonKind | undefined } | undefined
  /** How many of the tasks directly under it are done, where the board counts them. */
  progress: { done: number; total: number } | undefined
  under: readonly LineageNode[]
}

/** The work one team's view lists, and which of it the tree is about. */
export interface TeamWork {
  view: Pick<TeamView, 'team' | 'people' | 'work'>
  isOwn: (item: WorkItem) => boolean
}

type ParentItem = NonNullable<WorkItem['parents']>[number]
type Level = Omit<LineageNode, 'under'>
interface Ranked {
  node: LineageNode
  rank: number
}

/** On someone's hands: at work, waiting for release or next. One in the backlog waits for its turn, and a done one is over. */
const ON_HAND: readonly ShownStatus[] = ['inProgress', 'release', 'next']
const ORDER: readonly ShownStatus[] = [...ON_HAND, 'backlog', 'done', 'unknown']
const PRIORITIES: readonly ShownPriority[] = ['highest', 'high', 'medium', 'low', 'deferred']

/** A word of a later node is one this client does not know. */
const known = <T extends string>(words: readonly T[], word: T | undefined): T | 'unknown' | undefined => (word === undefined || words.includes(word) ? word : 'unknown')

function levelOf({ team, people }: TeamWork['view'], item: WorkItem | ParentItem, isOwn: boolean): Level {
  const { ref, title, status, assignee, priority, effectivePriority } = item
  const person = people.find(({ id }) => id === assignee)
  return {
    ref,
    team,
    title: shortTitle(printable(title)),
    state: known(ORDER, status),
    priority: known(PRIORITIES, effectivePriority),
    isFromParent: priority === undefined && effectivePriority !== undefined,
    isOwn,
    isBlocked: 'blocked' in item && item.blocked !== undefined,
    holder: assignee === undefined ? undefined : { label: person?.label ?? printable(assignee), kind: person?.kind },
    progress: 'children' in item ? item.children : undefined,
  }
}

/** The ways from a top down to a task as one tree: what they share stands once. Those at work come first, and what they are a part of with them. */
function grow(ways: readonly (readonly Level[])[]): readonly Ranked[] {
  const refs = [...new Set(ways.flatMap((way) => way.slice(0, 1).map(({ ref }) => ref)))]
  const grown = refs.map((ref): Ranked => {
    const here = ways.filter((way) => way[0]?.ref === ref)
    const tops = here.flatMap((way) => way.slice(0, 1))
    // A task that is one of its own is known better by itself than as what another is a part of, but for the count of what is under it.
    const top = tops.find(({ isOwn }) => isOwn) ?? (tops[0] as Level)
    const progress = tops.find((one) => one.progress !== undefined)?.progress
    const under = grow(here.map((way) => way.slice(1)))
    const ranks = [...(top.isOwn && top.state !== undefined ? [ORDER.indexOf(top.state)] : []), ...under.map(({ rank }) => rank)]
    return { node: { ...top, progress, under: under.map(({ node }) => node) }, rank: Math.min(...ranks) }
  })
  return grown.toSorted((a, b) => a.rank - b.rank)
}

/** The tasks that the teams' views list and the tree is about, each under all that it is a part of. Where two views disagree on that, as when one is an older copy, the first of them says it. */
export function lineageOf(teams: readonly TeamWork[]): readonly LineageNode[] {
  const ways = teams.flatMap(({ view, isOwn }) =>
    view.work.filter(isOwn).map((item) => {
      const parents = item.parents ?? [] // stand-in-ok(optional): the node leaves the parents out of a task that has none
      return [...parents.toReversed().map((parent) => levelOf(view, parent, false)), levelOf(view, item, true)]
    }),
  )
  const owns = ways.map((way) => way.at(-1)?.ref)
  return grow(ways.filter((_, index) => owns.indexOf(owns[index]) === index)).map(({ node }) => node)
}

/** The tasks a member has on hand in the teams that name them (`person`: how the team's view lists them), each under all that it is a part of. */
export const tasksOnHandOf = (memberships: ReadonlyArray<{ team: { view: TeamWork['view'] }; person: { id: string } }>): readonly LineageNode[] =>
  lineageOf(memberships.map(({ team: { view }, person }) => ({ view, isOwn: ({ assignee, status }) => assignee === person.id && ON_HAND.includes(status) })))

/** How many of a tree are what it is about. */
export const ownIn = (nodes: readonly LineageNode[]): number => nodes.reduce((sum, { isOwn, under }) => sum + (isOwn ? 1 : 0) + ownIn(under), 0)

/** The way from the top down to one task, by reference; none where it is not in the tree. */
export function pathTo(nodes: readonly LineageNode[], ref: string): readonly string[] {
  for (const node of nodes) {
    if (node.ref === ref) return [ref]
    const below = pathTo(node.under, ref)
    if (below.length > 0) return [node.ref, ...below]
  }
  return []
}
