// An in-memory stand-in for a home node's Client API. The same implementation serves the dev server
// (through `vite/mock-node-plugin.ts`) and the component tests (through an injected `fetch`).
import { STILL_READING } from '../api/stillReading.ts'
import { sampleReadings } from '../api/outcomesSamples'
import { createMockOutcomes } from './outcomes'
import { metricsAnswer, type MetricsVariant } from './metrics'
import { createMockTelemetry, type KeptSample } from './telemetry'
import { createMockWebPush, idOf } from './webPush'
import type { ClaimState } from '../claim/provisional'
import { createMockClaim, type MockClaimOptions } from './claim'
import type { About, PushToken, DecisionAnswer, DecisionEntry, Device, Envelope, Signed, DecisionLog, DecisionResult, Me, Message, MessageResult, OrgRef, PushSubscription, Session, StartedRecovery, TeamSnapshot, SnapshotSource } from '../api/clientApi.ts'
import type { HeldChange } from '../rootchange/changes'
import { sampleTeamView, type AnswerWith, type TeamView } from '../api/teamview.ts'
import { createMockDevices, isRefusal } from './devices.ts'
import { answerOf, capabilitiesOf, type FeatureOptions } from './features/index.ts'
import { failure, json } from './features/feature.ts'
import { answererView, isRefusedToGuest, type MockGuest } from './guest.ts'
import type { MeWithGuest } from '../guest/provisional.ts'
import { activityFor, MAX_EVENTS } from './activity.ts'
import { effortReport, withPlans } from './effort.ts'
import { evaluationReport } from './evaluation.ts'
import { earlierDecisions, fundingSources, MORE_ORGS, moreOrgDefinition, moreTeamViews, ORG_DEFINITION, siteTeamView, STALE_TEAM, UNREADABLE_TEAM, usageReport } from './fixtures.ts'

/** What the mock node says approves a first device on its machine. */
export const MOCK_DEVICE_COMMAND = '/usr/local/bin/agency --dir /var/agency device-add'

/** The token the mock node's index.html carries and its writes demand. */
export const MOCK_TOKEN = 'mock-token'

export interface MockNode {
  /** Answers a request the way the real node would. */
  handle: (request: Request) => Promise<Response>
  /** What `agency device-add` does on the node's terminal: adds the device that asked with this pairing code. */
  addDeviceFromTerminal: (pairingCode: string) => boolean
  /** The claim of a seat by link: what the owner does at the node (confirming the pairing code), and where it stands. */
  claim: { confirm: () => void; state: () => ClaimState | undefined; holdOtherKey: (pairingCode: string) => void }
  /** Push tokens registered so far, one entry per token, as the node keeps them. */
  pushTokens: () => ReadonlyArray<{ token: string; environment: string; label: string }>
  /** The tokens as the node keeps them: with the id a removal names, when they registered, and the device they name. */
  pushTokenEntries: () => ReadonlyArray<PushToken>
  /** The browsers subscribed through Web Push so far. */
  pushSubscriptions: () => readonly PushSubscription[]
  /** The samples of how long a client's calls took, as the node kept them from the reports it took (`POST /api/telemetry`). */
  telemetry: () => readonly KeptSample[]
  /** The node comes to know how a browser's push service answered: when it last took a notice, and when it last did not. */
  recordPushDelivery: (id: string, delivery: Pick<PushSubscription, 'lastSucceededAt' | 'lastFailure'>) => void
  /** Messages to agents that were taken, oldest first. */
  messages: () => readonly Signed<Message>[]
  /** Envelopes that were accepted, oldest first. */
  envelopes: () => readonly Signed<Envelope>[]
  /** Starts the node again: its write token changes, as it does each time the real node starts, and a page that holds the old one is refused. */
  restart: () => void
  /** Makes the node answer every call as Cloudflare Access does once the session has expired: a redirect to its login on another origin. */
  setSignInExpired: (isExpired: boolean) => void
  /** Decisions received so far, oldest first. They also appear in the decision log. */
  decisions: () => readonly DecisionAnswer[]
  /** What `agency root-cancel-recovery` does on the root key's node: the org has no recovery that waits any more. */
  cancelRecovery: (orgId: string) => void
  /** What `agency root-sign` does on the root key's node: no change waits for the signature any more. */
  signRootChanges: () => void
}

/** What the root's node says to the person who approved here, when it holds the change for its owner's `agency root-sign`. */
export const PENDING_ROOT_MESSAGE = 'Approved here; it takes effect once the root key\'s node signs it: run `agency root-sign` there.'

type MockNodeOptions = FeatureOptions & {
  /** Requests of the sample that are addressed to a seat or an external party the viewer answers for (request id → whom it is for), as `TeamSnapshot.relayedFor` says; the node, not the client, says it again in the decision log. */
  relayedFor?: Readonly<Record<string, { id: string; label: string }>>
  /** Makes a device change answer `pending`, as when the root's node holds it for its owner to sign: the device is not added. */
  pendingRoot?: boolean
  /** Changes that wait for the root key's signature, as `GET /api/me` tells the owner. */
  rootChanges?: readonly HeldChange[]
  /** Orgs (by id) whose recovery was started and waits, as `GET /api/me` says it. */
  recoveries?: Readonly<Record<string, StartedRecovery>>
  /** The moment the sample is shifted to, so times read as "an hour ago" whenever the node starts. */
  now?: Date
  /** Replaces the sample TeamView of the `app` team (already in the node's time frame). */
  view?: TeamView
  /** When set, the node answers every call with this status, to exercise error paths. */
  failWith?: number
  /** Adds the orgs Lab and Club, with a stuck team, a stale copy, a large team, and one that cannot be read. */
  moreOrgs?: boolean
  /** Makes the `site` team a stale copy that could not be refreshed for this reason. */
  siteError?: string
  /** Serves token use. Off by default, as the real node does not serve it yet and answers 404. */
  usage?: boolean
  /** Makes only the token use calls fail with this status. */
  usageFailsWith?: number
  /** The evaluation answer carries each team's participants, as it does for the team's owner (left out for anyone else). */
  participants?: boolean
  /** Serves the evaluation numbers. Off by default, as the real node does not serve them yet and answers 404. */
  evaluation?: boolean
  /** Makes only the evaluation calls fail with this status. */
  evaluationFailsWith?: number
  /** A team the evaluation routes leave out, naming it in `unavailable` with a reason, as the node does for a team that cannot answer. */
  evaluationUnavailableTeam?: string
  /** With `evaluationUnavailableTeam`: the number of answers that list it as still being read from GitHub, as a node does while it reads for the first time; it answers with the team after them. */
  evaluationStillReading?: number
  /** Serves the activity feed (the live screen). Off by default, as the real node does not serve it yet and answers 404. */
  activity?: boolean
  /** Makes only the activity calls fail with this status. */
  activityFailsWith?: number
  /** The time the feed is cut at: the clock by default, so that the feed goes on as the screen stays open. */
  activityClock?: () => number
  /** Devices the account already has in its org, so a test can decide without going through adding one. */
  devices?: ReadonlyArray<Pick<Device, 'id' | 'label' | 'publicKey' | 'custody'>>
  /** The orgs that list the account's devices, where it is more than the one org (each lists the same devices). */
  deviceOrgs?: readonly string[]
  /** False to leave out the node's own command for approving a device, as the node does for anyone but its owner. */
  deviceCommand?: boolean
  /** Starts with no request waiting on anyone, as a desk that has been cleared. */
  nothingWaiting?: boolean
  /** True for a node that ties a push registration to the device it names (the capability `pushDevice`): it takes `device` on a registration and drops the registrations of a device that is removed. Otherwise a registration that names one is refused as an unknown field, as an older node does. */
  pushDevice?: boolean
  /** What a message is answered when it is taken: `queued` (202, the default) or `delivered` (200). Needs `conversations`. */
  messageOutcome?: 'queued' | 'delivered'
  /** A refusal (409) with this reason for every new message. Needs `conversations`. */
  refuseMessagesWith?: string
  /** True for a node that takes a priority decision (the capability `prioritize`): the envelope kind `prioritize` answers no request, and the log keeps it. Otherwise the node refuses the kind, as an older node does. */
  prioritize?: boolean
  /** A node with the evaluation also serves where a team's tokens went by work type (`GET /api/orgs/{org}/effort`) and says so with the `effort` capability; `false` makes it a node without it: not listed, and the route answers 404. */
  effort?: boolean
  /** True for a node with Web Push: it gives its key and keeps a subscription for each browser. Otherwise those routes answer 404, as a node without `webPush`. */
  webPush?: boolean
  /** With `webPush`: every browser's push service has refused the last notice it was sent. */
  webPushFailing?: boolean
  /** The other home nodes the node's configuration names, as `GET /api/me` gives them to its owner; left out when not given. */
  homeNodes?: ReadonlyArray<{ label: string; url: string }>
  /** Says in `GET /api/me` whether the node hides titles (`hidesTitles`); left out when not given, as a node that does not say. */
  hidesTitles?: boolean
  /** Serves a hosted member (a guest of the node): `GET /api/me` names them, the team view is the answerer's, and the owner's routes answer 403. */
  guest?: MockGuest
  /** True for a node whose owner is reading: it serves the outcomes and readings (the shared samples). Otherwise those routes answer 403, as to anyone but the owner. */
  outcomes?: boolean
  /** Makes the outcomes routes answer this status, as a node that fails (503). */
  outcomesFailWith?: number
  /** The owner reads the node's own measurements (`/api/metrics`), as the variant says; without it the route answers 403, as to anyone but the owner. `'absent'` is a node that does not measure (404). */
  metrics?: MetricsVariant | 'absent'
  /** Makes the measurements route answer this status, as a node that fails (503). */
  metricsFailWith?: number
  /** A node that does not give the buckets of each hour (it does not know `hourBuckets`): of every series, or only of those of these route groups. */
  metricsWithoutHourBuckets?: boolean | readonly string[]
  /** A claim link the node has made for one seat (agency#201): the code, and how a redeem of it ends. Without it the claim routes answer 404. */
  claim?: MockClaimOptions
  /** Makes `POST /api/push/tokens` answer this status, as a node that does not serve it yet (404) or is failing. */
  pushTokensFailWith?: number
  /** Makes only the decision log calls fail with this status. */
  decisionLogFailsWith?: number
  /** Makes the team's node refuse every decision for this reason (HTTP 409). */
  refuseDecisionsWith?: string
  /** Starts the decision log with a few made earlier, one in each state. On by default; `false` starts it empty. */
  earlierDecisions?: boolean
  /** What the node reports for an accepted decision. */
  outcome?: DecisionResult['outcome']
}

const TIMESTAMP = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?Z$/

/** Shifts every RFC 3339 timestamp by `delta` ms. Calendar dates (`YYYY-MM-DD`) are left alone. */
function shiftTimes<T>(value: T, delta: number): T {
  if (typeof value === 'string') return (TIMESTAMP.test(value) ? new Date(Date.parse(value) + delta).toISOString() : value) as T
  if (Array.isArray(value)) return value.map((item) => shiftTimes(item, delta)) as T
  if (typeof value === 'object' && value !== null) {
    return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, shiftTimes(item, delta)])) as T
  }
  return value
}

const MINUTE = 60_000

/** Where an expired session is sent: another origin, as the access login is. */
const SIGN_IN_URL = 'https://login.agency.test/cdn-cgi/access/login'
const DECISIONS_PATH = '/api/decisions'
const DEFAULT_LIMIT = 50
const MAX_LIMIT = 200

/** The longest `title` and `choiceLabel` the node takes. */
const MAX_NOTE = 200
const ORG_PATH = /^\/api\/orgs\/([^/]+)$/
const OUTCOMES_PATH = /^\/api\/orgs\/([^/]+)\/outcomes(\/readings|\/observations)?$/
const EVALUATION_PATH = /^\/api\/orgs\/([^/]+)\/(evaluation|effort)$/
const TEAM_PATH = /^\/api\/orgs\/([^/]+)\/teams\/([^/]+)\/(view|usage|activity|envelopes)$/
const MESSAGES_PATH = /^\/api\/orgs\/([^/]+)\/teams\/([^/]+)\/messages$/
/** What the mock node says about itself: the capabilities it has by its options, as `testdata/about.sample.json` names them. */
const aboutOf = (options: FeatureOptions & { webPush?: boolean; pushDevice?: boolean; effort?: boolean; prioritize?: boolean }): About => ({
  node: '0.4.0',
  contracts: { federation: [1], signedText: [1], runtime: [1], clientApi: { current: 1, oldest: 1 } },
  capabilities: [...capabilitiesOf(options), ...(options.effort === true ? ['effort'] : []), ...(options.webPush === true ? ['webPush'] : []), ...(options.pushDevice === true ? ['pushDevice'] : []), ...(options.prioritize === true ? ['prioritize'] : [])],
})

const DEVICES_PATH = '/api/devices'
const PUSH_TOKENS_PATH = '/api/push/tokens'

const teamKey = (org: string, team: string): string => `${org}/${team}`

export function createMockNode(options: MockNodeOptions = {}): MockNode {
  const now = options.now ?? new Date()
  const sample: TeamView = options.view ?? shiftTimes(sampleTeamView, now.getTime() - Date.parse(sampleTeamView.generatedAt))
  const app: TeamView = options.nothingWaiting === true ? { ...sample, requests: [], people: sample.people.map(({ waitingOn: _waitingOn, ...rest }) => rest) } : sample
  const more = options.moreOrgs === true ? moreTeamViews(now) : []
  let views = new Map<string, TeamView>((options.guest === undefined ? [app, siteTeamView(app), ...more] : [answererView(app, options.guest)]).map((view) => [teamKey(view.org, view.team), view]))
  let received: readonly DecisionAnswer[] = []
  let isSignInExpired = false
  let writeToken = MOCK_TOKEN
  let readsOfEvaluation = 0
  let accepted: readonly Signed<Envelope>[] = []
  let sentMessages: readonly Signed<Message>[] = []
  let pushTokenEntries: ReadonlyArray<PushToken> = []
  let log: readonly DecisionEntry[] = options.earlierDecisions === false || options.guest !== undefined ? [] : earlierDecisions(now)

  let recoveries: Readonly<Record<string, StartedRecovery>> = options.recoveries ?? {}
  let rootChanges: readonly HeldChange[] = options.rootChanges ?? []

  const ownerMe: Me = {
    account: { id: 'alice', label: 'Alice', fingerprint: 'a1b2c3d4e5f6' },
    orgs: [
      {
        id: app.org,
        label: ORG_DEFINITION.label,
        isRoot: true,
        teams: [app, siteTeamView(app)].map((view) => ({ id: view.team, label: view.label, location: view.team === 'site' ? 'remote' : 'local', viewer: 'owner' })),
      },
      ...(options.moreOrgs === true
        ? MORE_ORGS.map((org) => ({ id: org.id, label: org.label, isRoot: true, teams: org.teams.map((team) => ({ id: team.id, label: team.label, location: team.location, viewer: 'owner' })) }))
        : []),
    ],
    funding: fundingSources(now),
    ...(options.homeNodes === undefined ? {} : { homeNodes: [...options.homeNodes] }),
    ...(options.hidesTitles === undefined ? {} : { hidesTitles: options.hidesTitles }),
  }
  // A hosted member is told their own member and their teams on this node, and no funding.
  const me: MeWithGuest =
    options.guest === undefined
      ? ownerMe
      : {
          account: { id: options.guest.member, label: options.guest.label, fingerprint: 'c0ffee123456' },
          orgs: [{ id: app.org, label: ORG_DEFINITION.label, isRoot: false, teams: [{ id: app.team, label: app.label, location: 'local', viewer: options.guest.member }] }],
          funding: [],
          guest: { member: options.guest.member, org: app.org },
        }
  const viewerName = options.guest?.member ?? 'owner'

  const sourceOf = (view: TeamView): SnapshotSource =>
    teamKey(view.org, view.team) === STALE_TEAM
      ? { kind: 'replica', fetchedAt: view.generatedAt, triedAt: new Date(now.getTime() - 5 * MINUTE).toISOString(), error: 'The team’s node did not answer.' }
      : view.team === 'site'
      ? { kind: 'replica', fetchedAt: new Date(now.getTime() - 2 * 60_000).toISOString(), triedAt: new Date(now.getTime() - 30_000).toISOString(), ...(options.siteError === undefined ? {} : { error: options.siteError }) }
      : { kind: 'local' }
  // The node's rule for the one viewer here, the team's owner: a request with no addressee, or addressed to them.
  const relayedForOf = (view: TeamView): Record<string, string> => Object.fromEntries(view.requests.flatMap((request): Array<[string, string]> => { const who = options.relayedFor?.[request.id]; return who === undefined ? [] : [[request.id, who.label]] }))
  const mineOf = (view: TeamView): string[] => view.requests.filter((request) => (request.to ?? 'owner') === viewerName || options.relayedFor?.[request.id] !== undefined).map((request) => request.id)
  // And who waits on them: the people whose `waitingOn` names the viewer.
  const waitingOnViewerOf = (view: TeamView): string[] => view.people.filter((person) => person.waitingOn?.kind === 'person' && person.waitingOn.person === viewerName).map((person) => person.id)
  const snapshotOf = (view: TeamView): TeamSnapshot => ({ view, viewer: viewerName, mine: mineOf(view), waitingOnViewer: waitingOnViewerOf(view), ...(Object.keys(relayedForOf(view)).length === 0 ? {} : { relayedFor: relayedForOf(view) }), source: sourceOf(view) })

  /** A write must carry the page's token and say it is JSON; answers the refusal, or the parsed body. */
  const readWrite = async (request: Request): Promise<Response | { body: unknown }> => {
    if (request.headers.get('x-agency-token') !== writeToken) return failure(403, 'missing or wrong write token')
    if (request.method !== 'DELETE' && request.headers.get('content-type') !== 'application/json') return failure(415, 'Send the body as application/json.')
    return { body: request.method === 'DELETE' ? null : await request.json().catch(() => null) }
  }

  const outcomes = createMockOutcomes(now)
  const telemetry = createMockTelemetry()
  const webPush = createMockWebPush(() => now.toISOString(), options.webPushFailing === true, options.pushDevice === true ? () => devices.deviceIds() : undefined)

  /** The node's own account, with the devices it holds: the signed routes check against them. */
  const devices = createMockDevices(options.deviceOrgs ?? [ORG_DEFINITION.org], me.account.id, options.devices ?? [])

  const decideSigned = async (request: Request, view: TeamView): Promise<Response> => {
    const write = await readWrite(request)
    if (write instanceof Response) return write
    const { body } = write
    if (typeof body !== 'object' || body === null || !('envelope' in body)) return failure(400, 'The decision body is malformed.')
    const refusal = await devices.checkEnvelope(view.org, view.team, body.envelope)
    if (refusal !== undefined) return failure(refusal.status, refusal.message)
    if (options.refuseDecisionsWith !== undefined) return failure(409, options.refuseDecisionsWith)
    const signed = body.envelope as Signed<Envelope>
    const { kind, target, payload } = signed.body
    const notes = body as { title?: string; choiceLabel?: string }
    // The node's note limit, counted in characters (Rust `chars`), not UTF-16 units.
    for (const [field, text] of [['title', notes.title], ['choiceLabel', notes.choiceLabel]] as const) {
      if (text !== undefined && [...text.trim()].length > MAX_NOTE) return failure(400, `${field} is at most ${MAX_NOTE} characters`)
    }
    const reply = await accept(view, { id: signed.body.id, signer: signed.signer, kind, target, text: payload.text, ...(payload.choice === undefined ? {} : { choice: payload.choice }), ...(notes.title === undefined ? {} : { title: notes.title }), ...(notes.choiceLabel === undefined ? {} : { choiceLabel: notes.choiceLabel }) })
    if (reply.ok) accepted = [...accepted, signed]
    return reply
  }

  const accept = async (view: TeamView, body: AnswerWith & { id?: string; signer?: string; text: string; choice?: string; choiceLabel?: string; title?: string }): Promise<Response> => {
    // A priority answers no request: the node keeps it in its log and the team's runtime writes the board.
    if (body.kind === 'prioritize' && options.prioritize !== true) return failure(400, 'malformed body')
    const target = body.kind === 'prioritize' ? undefined : view.requests.find((one) => one.answerWith.kind === body.kind && one.answerWith.target === body.target)
    if (target === undefined && body.kind !== 'prioritize') return failure(404, 'That request is not open.')
    received = [...received, { org: view.org, team: view.team, answerWith: target?.answerWith ?? { kind: body.kind, target: body.target }, title: body.title ?? '', text: body.text, ...(body.choice === undefined ? {} : { choice: body.choice }), ...(body.choiceLabel === undefined ? {} : { choiceLabel: body.choiceLabel })}]
    if (target !== undefined) views = new Map([...views, [teamKey(view.org, view.team), { ...view, requests: view.requests.filter((one) => one !== target) }]])
    const outcome = options.outcome ?? 'applied'
    const state: DecisionEntry['state'] =
      outcome === 'queued' ? { kind: 'queued', attempts: 0, nextAt: new Date(now.getTime() + 5 * MINUTE).toISOString() } : { kind: outcome === 'applied' ? 'applied' : 'delivered' }
    log = [
      // The log names a decision by its envelope's id, as the real node does.
      { id: body.id ?? `e-${log.length + 1}`, org: view.org, team: view.team, kind: body.kind, target: body.target, text: body.text, ...(body.signer === undefined ? {} : { signer: body.signer }), decidedAt: new Date().toISOString(), state, ...(body.title === undefined ? {} : { title: body.title }), ...(body.choice === undefined ? {} : { choice: body.choice }), ...(body.choiceLabel === undefined ? {} : { choiceLabel: body.choiceLabel }), ...(target === undefined || options.relayedFor?.[target.id] === undefined ? {} : { relayedFor: options.relayedFor[target.id] }) },
      ...log,
    ]
    return json({ outcome, ...(outcome === 'queued' ? { message: 'Its node is not reachable right now.' } : {}) } satisfies DecisionResult)
  }

  /** `POST .../messages`: the node checks the signed message as the real one does, keeps it, and answers where it is (202 `queued`, or 200 `delivered`). */
  const sendMessage = async (request: Request, org: string, team: string): Promise<Response> => {
    const write = await readWrite(request)
    if (write instanceof Response) return write
    const body = write.body as { message?: Signed<Message> } | null
    if (typeof body !== 'object' || body === null || body.message === undefined) return failure(400, 'The message body is malformed.')
    const refusal = await devices.checkMessage(org, team, body.message)
    if (refusal !== undefined) return failure(refusal.status, refusal.message)
    const known = sentMessages.find((one) => one.body.id === body.message?.body.id)
    if (known !== undefined && JSON.stringify(known) !== JSON.stringify(body.message)) return failure(409, 'Another message was taken under this id.')
    if (known === undefined && options.refuseMessagesWith !== undefined) return failure(409, options.refuseMessagesWith)
    if (known === undefined) sentMessages = [...sentMessages, body.message]
    const outcome = options.messageOutcome ?? 'queued'
    return json({ outcome } satisfies MessageResult, outcome === 'queued' ? 202 : 200)
  }

  const handleTeam = async (request: Request, url: URL, [, org = '', team = '', action = '']: RegExpExecArray): Promise<Response> => {
    if (teamKey(org, team) === UNREADABLE_TEAM && options.moreOrgs === true) return failure(503, 'The team’s node has not been reached yet.')
    const view = views.get(teamKey(org, team))
    if (view === undefined) return failure(404, 'No such team.')
    if (request.method === 'GET' && action === 'view') return json(snapshotOf(view))
    if (request.method === 'GET' && action === 'usage') {
      if (options.usageFailsWith !== undefined) return failure(options.usageFailsWith, 'Token usage could not be read.')
      if (options.usage !== true) return failure(404, 'Token usage is not available.')
      const days = Number(url.searchParams.get('days') ?? 14)
      return Number.isInteger(days) && days >= 1 && days <= 90 ? json(usageReport(view, days, now)) : failure(400, 'days must be between 1 and 90.')
    }
    if (request.method === 'GET' && action === 'activity') {
      if (options.activityFailsWith !== undefined) return failure(options.activityFailsWith, 'The activity could not be read.')
      if (options.activity !== true) return failure(404, 'The activity is not available.')
      const since = Date.parse(url.searchParams.get('since') ?? '')
      if (Number.isNaN(since)) return failure(400, 'since must be a time.')
      const limit = Math.min(MAX_EVENTS, Math.max(1, Number(url.searchParams.get('limit') ?? MAX_EVENTS)))
      // Agents of the org's other teams may write to this team's, and the other way round.
      const outsiders = [...views.values()].filter((other) => other.org === view.org && other.team !== view.team).flatMap((other) => other.people.filter((person) => person.kind === 'agent').map((person) => person.id))
      return json(activityFor(view, since, (options.activityClock ?? Date.now)(), limit, outsiders))
    }
    return request.method === 'POST' && action === 'envelopes' ? decideSigned(request, view) : failure(404, 'No such route.')
  }

  const handleEvaluation = (url: URL, org: string, route: string): Response => {
    if (options.evaluationFailsWith !== undefined) return failure(options.evaluationFailsWith, 'The evaluation could not be read.')
    if (options.evaluation !== true) return failure(404, 'The evaluation is not available.')
    const known = me.orgs.find((one) => one.id === org)
    if (known === undefined) return failure(404, 'No such organization.')
    const days = Number(url.searchParams.get('days') ?? 14)
    if (!Number.isInteger(days) || days < 1 || days > 90) return failure(400, 'days must be between 1 and 90.')
    const all = known.teams.map((team) => team.id)
    const stillReading = options.evaluationUnavailableTeam !== undefined && options.evaluationStillReading !== undefined && route === 'evaluation' && readsOfEvaluation++ < options.evaluationStillReading
    const left = options.evaluationUnavailableTeam === undefined || (options.evaluationStillReading !== undefined && !stillReading) ? undefined : options.evaluationUnavailableTeam
    const teams = all.filter((team) => team !== left)
    if (route === 'effort' && options.effort === false) return failure(404, 'No such route.')
    const report = route === 'effort' ? effortReport(org, teams, days, now) : evaluationReport(org, teams, days, now, options.participants === true)
    return json(left !== undefined && all.includes(left) ? { ...report, unavailable: [{ team: left, reason: stillReading ? STILL_READING : 'Its node did not answer.' }] } : report)
  }

  /** The owner's measurements of the node itself: 1 to 30 days, and nothing for anyone else. */
  const handleMetrics = (url: URL): Response => {
    if (options.metrics === 'absent') return failure(404, 'No such route.')
    if (options.metricsFailWith !== undefined) return failure(options.metricsFailWith, 'The measurements could not be read.')
    if (options.metrics === undefined) return failure(403, 'Only the owner reads these numbers.')
    const days = Number(url.searchParams.get('days') ?? '1')
    if (!Number.isInteger(days) || days < 1 || days > 30) return failure(400, 'days is 1 to 30.')
    // The buckets of each hour are given when they are asked for, by a node that has them.
    const asked = url.searchParams.get('hourBuckets') === '1'
    const without = options.metricsWithoutHourBuckets
    return json(metricsAnswer(now, days, options.metrics, (group) => asked && without !== true && !(Array.isArray(without) && without.includes(group))))
  }
  /** The owner's numbers: the shared samples and what was entered, over the days asked; anyone else is refused, as the node refuses them, even to read. */
  const handleOutcomes = async (request: Request, url: URL, org: string, part: string | undefined): Promise<Response> => {
    if (options.outcomesFailWith !== undefined) return failure(options.outcomesFailWith, 'The numbers could not be read.')
    if (options.outcomes !== true) return failure(403, 'Only the owner reads these numbers.')
    if (org !== ORG_DEFINITION.org) return failure(404, 'No such organization.')
    if (part === '/readings') return json(sampleReadings)
    if (part === '/observations') {
      if (request.method === 'POST') {
        const write = await readWrite(request)
        if (write instanceof Response) return write
        const entered = outcomes.enter(write.body)
        return outcomes.isRefusal(entered) ? failure(entered.status, entered.message) : json(entered)
      }
      const limit = Number(url.searchParams.get('limit') ?? 100)
      if (!Number.isInteger(limit) || limit < 1 || limit > 500) return failure(400, 'limit must be between 1 and 500.')
      const history = outcomes.history(url.searchParams.get('kpi') ?? '', limit)
      return outcomes.isRefusal(history) ? failure(history.status, history.message) : json(history)
    }
    const days = Number(url.searchParams.get('days') ?? 14)
    if (!Number.isInteger(days) || days < 1 || days > 90) return failure(400, 'days must be between 1 and 90.')
    return json(outcomes.answer(days))
  }

  /** The owner's write: the page's token and JSON, a lowercase-hex token, its environment, and a label. Idempotent per token. */
  const registerPushToken = async (request: Request): Promise<Response> => {
    if (options.pushTokensFailWith !== undefined) return failure(options.pushTokensFailWith, 'The node does not take push tokens.')
    const write = await readWrite(request)
    if (write instanceof Response) return write
    const { token, environment, label, device } = (write.body ?? {}) as Record<string, unknown>
    if (typeof token !== 'string' || !/^[0-9a-f]{32,200}$/.test(token)) return failure(400, 'The token is hex of 32 to 200 characters.')
    if (environment !== 'sandbox' && environment !== 'production') return failure(400, 'The environment is sandbox or production.')
    if (typeof label !== 'string' || label.trim() === '') return failure(400, 'The label is missing.')
    // As for a subscription: a node without `pushDevice` refuses a field it does not know, and one with it takes `device` only for a current device.
    if (device !== undefined && (typeof device !== 'string' || options.pushDevice !== true || !devices.deviceIds().has(device))) return failure(400, options.pushDevice === true ? 'That is not a device of this account.' : 'Unknown field `device`.')
    pushTokenEntries = [...pushTokenEntries.filter((one) => one.token !== token), { id: idOf(token), token, environment, label, registeredAt: now.toISOString(), events: ['request'], ...(typeof device === 'string' ? { device } : {}) }]
    return json({})
  }

  const handleDevices = async (request: Request, url: URL): Promise<Response> => {
    // The node tells its owner the command that approves a device on its machine; a loopback request is the owner's.
    if (request.method === 'GET' && url.pathname === DEVICES_PATH) return json(options.deviceCommand === false || options.guest !== undefined ? devices.list() : { ...devices.list(), node: { url: 'http://127.0.0.1:4400', dataDir: '/var/agency', command: MOCK_DEVICE_COMMAND } })
    const write = request.method === 'POST' ? await readWrite(request) : undefined
    if (write === undefined) return failure(404, 'No such route.')
    if (write instanceof Response) return write
    if (url.pathname === `${DEVICES_PATH}/requests`) {
      const asked = await devices.request(write.body)
      return isRefusal(asked) ? failure(asked.status, asked.message) : json(asked)
    }
    if (url.pathname === `${DEVICES_PATH}/changes`) {
      if (options.pendingRoot === true) return json({ outcome: 'pending', message: PENDING_ROOT_MESSAGE })
      const refusal = await devices.change(write.body)
      if (refusal === 'held') return json({ outcome: 'pending', message: PENDING_ROOT_MESSAGE })
      if (refusal === undefined) {
        // A node that ties registrations to devices drops the ones that name a device that is no longer the account's.
        const body = (write.body as { body?: { op?: string } } | null)?.body
        if (options.pushDevice === true && body?.op === 'remove') {
          webPush.dropWithoutDevice(devices.deviceIds())
          pushTokenEntries = pushTokenEntries.filter((one) => one.device === undefined || devices.deviceIds().has(one.device))
        }
      }
      return refusal === undefined ? json({ outcome: 'applied' }) : failure(refusal.status, refusal.message)
    }
    return failure(404, 'No such route.')
  }

  const claim = createMockClaim(options.claim)

  const handle = async (request: Request): Promise<Response> => {
    if (isSignInExpired) return new Response(null, { status: 302, headers: { location: SIGN_IN_URL } })
    if (options.failWith !== undefined) return failure(options.failWith, 'The node is unavailable.')
    const url = new URL(request.url, 'http://mock.local')
    if (options.guest !== undefined && isRefusedToGuest(url.pathname)) return failure(403, 'Not for a hosted member.')
    if (request.method === 'GET' && url.pathname === '/api/me') return json({ ...me, orgs: me.orgs.map((org): OrgRef => (recoveries[org.id] === undefined ? org : { ...org, recovery: recoveries[org.id] })), ...(rootChanges.length === 0 ? {} : { rootChanges }) })
    if (request.method === 'GET' && url.pathname === '/api/session') return json({ writeToken, now: new Date().toISOString() } satisfies Session)
    if (request.method === 'GET' && url.pathname === '/api/about') return json(aboutOf({ ...options, effort: options.evaluation === true && options.effort !== false }))
    if (request.method === 'GET' && url.pathname === DECISIONS_PATH) {
      if (options.decisionLogFailsWith !== undefined) return failure(options.decisionLogFailsWith, 'The decision log could not be read.')
      const limit = Number(url.searchParams.get('limit') ?? DEFAULT_LIMIT)
      return json({ entries: log.slice(0, Math.min(MAX_LIMIT, Math.max(1, limit))) } satisfies DecisionLog)
    }
    const claimed = claim.handle(request, url, () => readWrite(request))
    if (claimed !== undefined) return claimed
    if (url.pathname === PUSH_TOKENS_PATH && request.method === 'POST') return registerPushToken(request)
    if (url.pathname === PUSH_TOKENS_PATH && request.method === 'GET') return json({ tokens: pushTokenEntries.map((one) => ({ ...one, token: one.token.slice(-8) })) })
    const tokenRemoval = /^\/api\/push\/tokens\/([^/]+)$/.exec(url.pathname)
    if (tokenRemoval !== null && request.method === 'DELETE') {
      const write = await readWrite(request)
      if (write instanceof Response) return write
      const named = decodeURIComponent(tokenRemoval[1] ?? '')
      pushTokenEntries = pushTokenEntries.filter((one) => one.id !== named && one.token !== named)
      return new Response(null, { status: 204 })
    }
    if (options.webPush === true) {
      const answered = webPush.handle(request, url, () => readWrite(request))
      if (answered !== undefined) return answered
    }
    const reported = telemetry.handle(request, url, () => readWrite(request))
    if (reported !== undefined) return reported
    if (url.pathname.startsWith(DEVICES_PATH)) return handleDevices(request, url)
    const messagesMatch = MESSAGES_PATH.exec(url.pathname)
    if (messagesMatch !== null && request.method === 'POST' && options.conversations === true) return sendMessage(request, decodeURIComponent(messagesMatch[1] ?? ''), decodeURIComponent(messagesMatch[2] ?? ''))
    const featured = answerOf(request, url, { ...options, sentMessages: () => sentMessages, messageOutcome: options.messageOutcome }, { now })
    if (featured !== undefined) return featured
    const orgMatch = ORG_PATH.exec(url.pathname)
    if (request.method === 'GET' && orgMatch) {
      const extra = options.moreOrgs === true ? MORE_ORGS.find((org) => org.id === orgMatch[1]) : undefined
      if (extra !== undefined) return json(moreOrgDefinition(extra))
      return orgMatch[1] === ORG_DEFINITION.org ? json({ ...ORG_DEFINITION, teams: withPlans(ORG_DEFINITION.teams) }) : failure(404, 'No such organization.')
    }
    if (request.method === 'GET' && url.pathname === '/api/metrics') return handleMetrics(url)
    const outcomesMatch = OUTCOMES_PATH.exec(url.pathname)
    if (outcomesMatch !== null && (request.method === 'GET' || (request.method === 'POST' && outcomesMatch[2] === '/observations'))) return handleOutcomes(request, url, outcomesMatch[1] ?? '', outcomesMatch[2])
    const evaluationMatch = EVALUATION_PATH.exec(url.pathname)
    if (request.method === 'GET' && evaluationMatch) return handleEvaluation(url, evaluationMatch[1] ?? '', evaluationMatch[2] ?? '')
    const teamMatch = TEAM_PATH.exec(url.pathname)
    return teamMatch ? handleTeam(request, url, teamMatch) : failure(404, 'No such route.')
  }

  return {
    handle,
    restart: () => {
      writeToken = `${MOCK_TOKEN}-restarted`
    },
    setSignInExpired: (isExpired) => {
      isSignInExpired = isExpired
    },
    decisions: () => received,
    envelopes: () => accepted,
    messages: () => sentMessages,
    pushTokens: () => pushTokenEntries.map(({ token, environment, label }) => ({ token, environment, label })),
    pushTokenEntries: () => pushTokenEntries,
    pushSubscriptions: () => webPush.subscriptions(),
    telemetry: telemetry.kept,
    recordPushDelivery: webPush.recordDelivery,
    addDeviceFromTerminal: devices.addFromTerminal,
    signRootChanges: () => {
      rootChanges = []
    },
    cancelRecovery: (orgId) => {
      recoveries = Object.fromEntries(Object.entries(recoveries).filter(([id]) => id !== orgId))
    },
    claim: { confirm: claim.confirm, state: claim.state, holdOtherKey: claim.holdOtherKey },
  }
}
