import type { RequestHold, RequestInTalk, TeamSnapshot, SnapshotSource } from './clientApi'
import type { TeamView } from './teamview'

/** A team as the app uses it: what the team reported, and who the viewer is in it. */
export interface Team {
  view: TeamView
  /** The team runtime's name for the person the viewer answers for; absent when the team does not address the viewer. */
  viewer: string | undefined
  source: SnapshotSource
  /** Ids of the requests that are the viewer's to decide: the node's rule (docs/protocol.md, "Requests"), never worked out here. */
  mine: ReadonlySet<string>
  /** The viewer's requests that they put off, which are not in `mine`. */
  held?: ReadonlyMap<string, RequestHold>
  changed?: ReadonlySet<string>
  hasGroups?: boolean
  /** The viewer's requests that they are in talk about, which are not in `mine`. */
  inTalk?: ReadonlyMap<string, RequestInTalk>
  /** The ids of the team's people who wait on the viewer: the node's rule, never worked out here. */
  waitingOnViewer: ReadonlySet<string>
  /** For each request addressed to a seat or an external party that the viewer answers for: the label of whom it is for (the node's `relayedFor`). */
  relayedFor: ReadonlyMap<string, string>
  /** Which participant of the team is which agent of the org: the runtime's name for it (a view's person `id`) to the org agent's id, as the home node says (never matched by label). */
  agentParties: ReadonlyMap<string, string>
  /** Which participant of the team is which person of the org: the runtime's name for them to the org person's id, as the home node says (never matched by name or label); empty for a team whose node does not say it. */
  personParties: ReadonlyMap<string, string>
}

export const toTeam = (snapshot: TeamSnapshot, hasGroups = false): Team => ({
  view: snapshot.view,
  viewer: snapshot.viewer,
  source: snapshot.source,
  mine: new Set(snapshot.mine),
  ...(hasGroups ? { hasGroups } : {}),
  ...(hasGroups && 'changed' in snapshot && Array.isArray(snapshot.changed) && snapshot.changed.every((id) => typeof id === 'string') ? { changed: new Set<string>(snapshot.changed) } : {}),
  ...(!hasGroups || snapshot.held === undefined ? {} : { held: new Map(Object.entries(snapshot.held)) }),
  ...(!hasGroups || snapshot.inTalk === undefined ? {} : { inTalk: new Map(Object.entries(snapshot.inTalk)) }),
  waitingOnViewer: new Set(snapshot.waitingOnViewer ?? [] /* stand-in-ok(optional): the node leaves the list out when it is empty, in an answer that has come */),
  // A label with nothing in it is no one to say a request is for.
  // stand-in-ok(optional): the node leaves the list out when no participant is an agent of the org, and for a guest, in an answer that has come.
  agentParties: new Map((snapshot.agentParties ?? []).map((party) => [party.name, party.id])),
  // stand-in-ok(optional): the node leaves the list out when no participant is a person of the org, for a guest, and for a team whose node does not say it, in an answer that has come.
  personParties: new Map((snapshot.personParties ?? []).map((party) => [party.name, party.id])),
  relayedFor: new Map(Object.entries(snapshot.relayedFor ?? {} /* stand-in-ok(optional): the node leaves it out when no request is for a seat the viewer answers for, in an answer that has come */).filter(([, label]) => label.trim() !== '')),
})

/**
 * The team under the name its org gives it (`TeamRef.label`, the unit's label in the definition): the label in the team's own view is what the team's runtime calls itself,
 * which can be an id. Every screen that says a team's name reads it from the view, so the view is the one place it is put right.
 */
export const named = (team: Team, label: string): Team => (team.view.label === label ? team : { ...team, view: { ...team.view, label } })

export const teamKey = (team: Team): string => `${team.view.org}/${team.view.team}`

/** The key of one request among all the teams': what the desk opens by, and what a decision made on it is kept under until the node has it. */
export const requestKey = (view: Pick<TeamView, 'org' | 'team'>, request: { id: string }): string => `${view.org}:${view.team}:${request.id}`

/** What a decision of the node's log that answers a request is about: the kind and target of its envelope, which the request says as its `answerWith` (docs/protocol.md). The target of a judgement is a work item, not the request's id. */
export const answerKey = (view: Pick<TeamView, 'org' | 'team'>, answerWith: { kind: string; target: string }): string => JSON.stringify([view.org, view.team, answerWith.kind, answerWith.target])

const WORDS = 'words:'

/**
 * The key of words with no option picked, kept in the browser (under the request's `requestKey`) or held in the node's log (under its `answerKey`): they decide a
 * request that has no options, and on one that has options they are a comment, which decides nothing (docs/protocol.md, "Comments").
 */
export const wordsKey = (key: string): string => `${WORDS}${key}`

export const isWordsKey = (key: string): boolean => key.startsWith(WORDS)

/**
 * The keys under which something done with a request is kept: in the browser under its id, in the node's log under what its envelope answers. Words with no option picked are among them only
 * where `withWords` says so of the request.
 */
export const keysOf = ({ view }: Team, request: TeamView['requests'][number], withWords: boolean): readonly string[] => {
  const keys = [requestKey(view, request), answerKey(view, request.answerWith)]
  return withWords ? [...keys, ...keys.map(wordsKey)] : keys
}

/** The team without the requests that were decided and are not yet done with (kept in the browser or queued at the node): they are not waiting on anyone any more. The same team when none of them is in it. */
export function withoutDecided(team: Team, decided: ReadonlySet<string>): Team {
  const isDecided = (request: TeamView['requests'][number]): boolean => keysOf(team, request, request.options.length === 0).some((key) => decided.has(key))
  if (decided.size === 0 || !team.view.requests.some(isDecided)) return team
  const left = team.view.requests.filter((request) => !isDecided(request))
  // What the node says is the viewer's to decide (`mine`) is cut to what is left: every count that reads it leaves the decided request too.
  return { ...team, view: { ...team.view, requests: left }, mine: new Set([...team.mine].filter((id) => left.some((request) => request.id === id))) }
}
