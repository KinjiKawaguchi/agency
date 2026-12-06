// The order the screen of all the work shows things in: by each one's effective priority, as its team's runtime gave it, Highest first, and those
// with none last. It is the order the work is handed out in (docs/glossary.md, "Priority"); the screen works out no priority of its own, and inside
// a group it keeps the order the node gave.
import type { OrgTicketsAnswer, ShownEpic, ShownPriority, ShownTicket } from '../../../api/ticketsAnswers'

/** A group of the screen: one effective priority, or none. A word the web does not know is a group of its own, before none. */
export type PriorityGroup = ShownPriority | 'none'

export const GROUP_ORDER: readonly PriorityGroup[] = ['highest', 'high', 'medium', 'low', 'deferred', 'unknown', 'none']

/** One thing on the screen and the org team whose node answered for it. */
export interface Placed<T> {
  team: string
  item: T
}

export interface Grouped<T> {
  priority: PriorityGroup
  items: ReadonlyArray<Placed<T>>
}

/** `items` in the groups of `GROUP_ORDER`, leaving out the groups that hold nothing. */
export function grouped<T extends ShownTicket>(items: ReadonlyArray<Placed<T>>): ReadonlyArray<Grouped<T>> {
  return GROUP_ORDER.map((priority) => ({ priority, items: items.filter(({ item }) => (item.effectivePriority ?? 'none') === priority) })).filter((group) => group.items.length > 0)
}

/** Every epic of the answer, team by team in the order the node gave. */
export const epicsOf = (answer: OrgTicketsAnswer): ReadonlyArray<Placed<ShownEpic>> => answer.teams.flatMap((team) => team.epics.map((item) => ({ team: team.team, item })))

/** Every ticket in no epic, team by team in the order the node gave. */
export const looseOf = (answer: OrgTicketsAnswer): ReadonlyArray<Placed<ShownTicket>> => answer.teams.flatMap((team) => team.withoutEpic.map((item) => ({ team: team.team, item })))

/** Whether an epic is finished: it is done itself and so is every child. One that is done with a child still open is not, so open work is never folded away. */
export const isFinished = (epic: ShownEpic): boolean => epic.status === 'done' && epic.children.every((child) => child.status === 'done')

/** The epics that still have work, and those that are finished, each in the order the node gave. */
export function splitFinished(epics: ReadonlyArray<Placed<ShownEpic>>): { open: ReadonlyArray<Placed<ShownEpic>>; finished: ReadonlyArray<Placed<ShownEpic>> } {
  return { open: epics.filter(({ item }) => !isFinished(item)), finished: epics.filter(({ item }) => isFinished(item)) }
}

/** The most open tickets of one group drawn at once; a group with more has them folded under their count, so a screen never draws thousands of rows. */
export const MOST_OPEN_SHOWN = 100

/** A group's tickets that still have work (anything but done, a status the web does not know included), and those that are done, each in the order the node gave. */
export function splitDone<T extends ShownTicket>(items: ReadonlyArray<Placed<T>>): { open: ReadonlyArray<Placed<T>>; done: ReadonlyArray<Placed<T>> } {
  return { open: items.filter(({ item }) => item.status !== 'done'), done: items.filter(({ item }) => item.status === 'done') }
}

/** How far an epic is: its children that are done, out of all of them. */
export const progressOf = (epic: ShownEpic): { done: number; total: number } => ({ done: epic.children.filter((child) => child.status === 'done').length, total: epic.children.length })

/** Where a ticket's place in the order comes from: its own priority, its epic's, or nowhere. */
export function sourceOf(ticket: ShownTicket): 'own' | 'epic' | 'none' {
  if (ticket.priority !== undefined) return 'own'
  return ticket.effectivePriority === undefined ? 'none' : 'epic'
}
