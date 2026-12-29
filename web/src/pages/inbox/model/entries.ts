import type { Me } from '@/api/clientApi'
import { placeLabel } from '@/shared/orgMark'
import { printable } from '@/shared/printable'
import type { HeldChange } from '@/rootchange/changes'
import type { Named } from '@/entities/participant'
import { blockedPeople, lastAtOf, type DeskItem } from '@/entities/request'
import type { PersonStatus, TeamView } from '@/api/teamview'
import type { ListKind } from './kinds'

/** A request the inbox lists, with what its card says of it, worked out once. */
export interface RequestEntry {
  type: 'request'
  /** The key the request is opened by. */
  key: string
  item: DeskItem
  /** The request is the viewer's to decide or answer; otherwise it waits for another member and the viewer may read it. */
  isMine: boolean
  kind: Exclude<ListKind, 'sign'>
  org: string
  team: string
  orgLabel: string
  teamLabel: string
  /** The label of whoever raised it. */
  raisedBy: string
  /** When the last post was made: the last message of the thread, or the request itself. */
  lastAt: string
  /** The posts of the request: the first explanation and each message after it. */
  posts: number
  /** How many members cannot go on until it is decided. */
  waiting: number
}

/** A change that waits for the root key's signature: in the list, but no request, and decided at the root key's node. */
export interface SignEntry {
  type: 'sign'
  key: string
  kind: 'sign'
  org: string
  orgLabel: string
  change: HeldChange
}

export type InboxEntry = RequestEntry | SignEntry

const orgLabelOf = (me: Me, id: string): string => me.orgs.find((org) => org.id === id)?.label ?? id

export function requestEntryOf(me: Me, item: DeskItem): RequestEntry {
  const thread = item.request.thread ?? [] /* stand-in-ok(optional): the node leaves the thread out when a request has none, in an answer that has come */
  return {
    type: 'request',
    key: item.key,
    item,
    isMine: item.isMine,
    kind: 'request',
    org: item.view.org,
    team: item.view.team,
    orgLabel: orgLabelOf(me, item.view.org),
    teamLabel: item.view.label,
    raisedBy: item.drafter?.label ?? printable(item.request.from),
    lastAt: lastAtOf(item.request),
    posts: 1 + thread.length,
    waiting: blockedPeople(item).length,
  }
}

/**
 * Someone a request names, for their card: none for what is not a person on the team, such as the board, and none before the team's view has said who they are. `by` is the org's own id
 * of the one who wrote a post, where the post gives it: they are found by that alone, since a team may call two of them by one name.
 */
export function namedIn(view: TeamView | undefined, person: PersonStatus | undefined, by?: string): Named | undefined {
  if (view === undefined || person === undefined) return undefined
  const named = { name: person.label, kind: person.kind, org: view.org, team: view.team, teamLabel: view.label }
  return by === undefined ? { ...named, participant: person.id } : { ...named, member: by }
}

export const signEntryOf = (me: Me, change: HeldChange): SignEntry => ({ type: 'sign', key: `sign:${change.id}`, kind: 'sign', org: change.org, orgLabel: orgLabelOf(me, change.org), change })

/** Whom a request waits for, by name: the person the team lists, or the name the team gave, made printable; nothing for a request that is the viewer's. */
export const deciderOf = (item: DeskItem): string | undefined => (item.isMine ? undefined : (item.decider?.label ?? (item.request.to === undefined ? undefined : printable(item.request.to))))

/** The place a request is from, as a card says it: the org too only for someone who belongs to more than one. */
export const placeOf = (entry: RequestEntry, isManyOrgs: boolean): string => placeLabel(entry.orgLabel, entry.teamLabel, isManyOrgs)

/** The org of a change that waits for a signature, as a tag says it. */
export const placeLabelOf = (entry: SignEntry): string => entry.orgLabel
