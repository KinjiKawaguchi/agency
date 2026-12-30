import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import type { ApiClient } from '../../api/client'
import { checked } from '../../api/calls/transport'
import { activityCalls } from '../../api/calls/activity'
import { budgetCalls } from '../../api/calls/budget'
import { draftCalls } from '../../api/calls/orgDraft'
import { chartCalls } from '../../api/calls/chart'
import { claimCalls } from '../../api/calls/claim'
import { convergenceCalls } from '../../api/calls/convergence'
import { destinationCalls } from '../../api/calls/destinations'
import { heldApprovalCalls } from '../../api/calls/heldApprovals'
import { historyCalls } from '../../api/calls/history'
import { membersCalls } from '../../api/calls/members'
import { metricsCalls } from '../../api/calls/metrics'
import { kpiSourcesCalls } from '../../api/calls/kpiSources'
import { outcomesCalls } from '../../api/calls/outcomes'
import { pluginsCalls } from '../../api/calls/plugins'
import { seatClaimsCalls } from '../../api/calls/seatClaims'
import { WAITING_CLAIM } from '../../mock/features/members'
import { ticketsCalls } from '../../api/calls/tickets'
import { permissionsCalls } from '../../api/calls/orgPermissions'
import { agentPermissions } from '../permissions'
import { timelinesCalls } from '../../api/calls/timelines'
import { unitPluginsCalls } from '../../api/calls/unitPlugins'
import { usageCalls } from '../../api/calls/usage'
import { at } from '../../api/routes'
import { convergenceAt } from '../../mock/features/convergence'
import { projectsProgressAt } from '../../mock/features/projectProgress'
import { unitReadingsAt } from '../../mock/features/unitReadings'
import { readProjectsProgress } from '../../pages/org-chart/ui/tabs/tasks/progress/projectsProgressAnswers'
import { fundingFor } from '../../pages/org-chart/ui/tabs/budget/funding'
import { readFunding } from '../../pages/org-chart/ui/tabs/budget/fundingAnswers'
import { readUnitBudgets } from '../../pages/org-chart/ui/tabs/budget/unitBudgetAnswers'
import { VECTOR_TERMS } from '../heldTerms'
import { replaceAt, type Node } from './tree'

/**
 * One way the web client reads what a node sends: the real call of the client, with a transport that answers every path as the mock node does except the one under test,
 * which gets the case's bytes and a status. `fixtures` are good answers for it, shared with the iPhone and Android apps (`testdata/`).
 */
export interface Surface {
  name: string
  /** The path of the call, which the bytes under test answer. */
  path: string
  fixtures: readonly Node[]
  run: (api: ApiClient) => Promise<unknown>
}

const read = (file: string): Node => JSON.parse(readFileSync(resolve(process.cwd(), '..', 'testdata', file), 'utf8')) as Node

const ORG = 'acme'
const TEAM = 'app'

/** The team's answer with the request that carries an explanation put in place of its first request. */
function snapshotWithExplanation(): Node {
  return replaceAt(read('client/team-snapshot-local.json'), ['view', 'requests', 0], read('request-explanation.sample.json'))
}

/** Every GET call of the client, with the shared fixtures that are good answers for it. A call added to the client is added here, or `surfaces.test.ts` says so. */
export const SURFACES: readonly Surface[] = [
  { name: 'me', path: '/api/me', fixtures: ['me', 'me-member', 'me-funding', 'me-home-nodes', 'me-hides-titles', 'me-root-changes'].map((name) => read(`client/${name}.json`)), run: (api) => api.me() },
  { name: 'about', path: '/api/about', fixtures: [read('about.sample.json')], run: (api) => api.about() },
  {
    name: 'teamSnapshot',
    path: `/api/orgs/${ORG}/teams/${TEAM}/view`,
    fixtures: [read('client/team-snapshot-local.json'), read('client/team-snapshot-replica.json'), snapshotWithExplanation()],
    run: (api) => api.teamSnapshot(ORG, TEAM),
  },
  { name: 'orgDefinition', path: `/api/orgs/${ORG}`, fixtures: [read('client/org.json'), read('client/org-in-units.json')], run: (api) => api.orgDefinition(ORG) },
  { name: 'decisions', path: '/api/decisions', fixtures: [read('client/decision-log.json'), read('client/decision-log-member.json')], run: (api) => api.decisions(50) },
  { name: 'decision', path: '/api/decisions/01010101010101010101010101010101', fixtures: [read('client/decision-entry.json')], run: (api) => api.decision('01010101010101010101010101010101') },
  { name: 'devices', path: '/api/devices', fixtures: [read('client/device-list.json'), read('client/device-list-p256.json')], run: (api) => api.devices() },
  {
    name: 'draftAsked', path: `/api/orgs/${ORG}/draft/asked/${'a'.repeat(32)}`,
    fixtures: [{ org: ORG, once: 'a'.repeat(32), state: 'waiting', code: '0000-0000-0000', machine: 'Studio' }],
    run: (api) => api.calls(draftCalls).draftAsked(ORG, 'a'.repeat(32), new AbortController().signal),
  },
  { name: 'draftBase', path: `/api/orgs/${ORG}/draft`, fixtures: [{ definition: read('client/org-in-units.json'), digest: 'a'.repeat(64) }], run: (api) => api.calls(draftCalls).draftBase(ORG, new AbortController().signal) },
  { name: 'orgChart', path: `/api/orgs/${ORG}/chart`, fixtures: [read('client/org-chart.json'), read('client/org-chart-in-units.json'), read('orgchart.sample.json')], run: (api) => api.calls(chartCalls).orgChart(ORG) },
  { name: 'budget', path: `/api/orgs/${ORG}/teams/${TEAM}/budget`, fixtures: [read('budget.sample.json')], run: (api) => api.calls(budgetCalls).budget(ORG, TEAM) },
  { name: 'timelines', path: `/api/orgs/${ORG}/teams/${TEAM}/timelines`, fixtures: [read('timelines.sample.json')], run: (api) => api.calls(timelinesCalls).timelines(ORG, TEAM) },
  { name: 'conversations', path: '/api/conversations', fixtures: [read('conversation-list.sample.json')], run: (api) => api.conversations() },
  {
    name: 'conversation',
    path: `/api/orgs/${ORG}/teams/${TEAM}/conversations/lead`,
    fixtures: [read('conversation.client.sample.json')],
    run: (api) => api.conversation(ORG, TEAM, 'lead'),
  },
  { name: 'usage', path: `/api/orgs/${ORG}/teams/${TEAM}/usage`, fixtures: [read('client/usage.json'), read('tokenusage.sample.json')], run: (api) => api.calls(usageCalls).usage(ORG, TEAM, 7) },
  { name: 'claimState', path: '/api/claim', fixtures: [{ state: 'waiting', seat: 'Frontend', org: 'acme', pairingCode: '123456' }, { state: 'in', seat: 'Frontend', org: 'acme', pairingCode: '123456' }], run: (api) => api.calls(claimCalls).claimState() },
  { name: 'kpiSources', path: `/api/orgs/${ORG}/kpi-sources`, fixtures: [{ sources: [{ kpi: 'lead-time', unit: 'app', plugin: 'uptime', output: 'answers' }] }], run: (api) => api.calls(kpiSourcesCalls).kpiSources(ORG) },
  {
    name: 'numberHistory',
    path: `/api/orgs/${ORG}/outcomes/observations`,
    fixtures: [[{ kpi: 'revenue', date: '2026-11-24', value: 12.5, source: { kind: 'manual' }, enteredAt: '2026-11-24T10:00:00Z', enteredBy: 'alice', note: 'a note' }, { kpi: 'revenue', date: '2026-11-23', value: 10, source: { kind: 'import' }, enteredAt: '2026-11-23T10:00:00Z', enteredBy: 'bob' }]],
    run: (api) => api.calls(outcomesCalls).numberHistory(ORG, 'revenue', 20),
  },
  {
    name: 'unitBudgets',
    path: `/api/orgs/${ORG}/budget`,
    fixtures: [read('unitbudgets.sample.json')],
    run: (api) => api.calls(({ get }) => get<unknown>(at('GET /api/orgs/{org}/budget', { org: ORG }))).then(checked((value: unknown) => readUnitBudgets(value, ORG))),
  },
  { name: 'funding', path: '/api/funding', fixtures: [(read('progress.sample.json') as unknown as { funding: Node }).funding], run: (api) => api.calls(({ get }) => get<unknown>(at('GET /api/funding'))).then(checked(readFunding)) },
  {
    name: 'projectsProgress',
    path: `/api/orgs/${ORG}/progress/projects`,
    fixtures: [projectsProgressAt(ORG, new Date('2026-12-07T12:00:00Z')) as Node],
    run: (api) => api.calls(({ get }) => get<unknown>(at('GET /api/orgs/{org}/progress/projects', { org: ORG }))).then(checked(readProjectsProgress)),
  },
  { name: 'progress', path: `/api/orgs/${ORG}/progress`, fixtures: [read('progress.sample.json')], run: (api) => fundingFor(api, ORG) },
  { name: 'plugins', path: '/api/plugins', fixtures: [(read('plugins.sample.json') as unknown as { list: Node }).list], run: (api) => api.calls(pluginsCalls).plugins() },
  // The terms of an approval of a held change, as `testdata/vectors.json` pins them: the reader refuses what it would not digest as it shows it.
  { name: 'heldApprovalTerms', path: `/api/orgs/${ORG}/root-changes/${VECTOR_TERMS.change.id}/approval`, fixtures: [VECTOR_TERMS as unknown as Node], run: (api) => api.calls(heldApprovalCalls).heldApprovalTerms(ORG, VECTOR_TERMS.change.id) },
  { name: 'unitPlugins', path: `/api/orgs/${ORG}/units/${TEAM}/plugins`, fixtures: [(read('plugins.sample.json') as unknown as { unit: Node }).unit], run: (api) => api.calls(unitPluginsCalls).unitPlugins(ORG, TEAM, 'en') },
  { name: 'orgPlugins', path: `/api/orgs/${ORG}/plugins`, fixtures: [(read('plugins.sample.json') as unknown as { org: Node }).org], run: (api) => api.calls(unitPluginsCalls).orgPlugins(ORG) },
  { name: 'vapidKey', path: '/api/push/vapid', fixtures: [read('client/push-vapid.json')], run: (api) => api.vapidKey() },
  { name: 'pushSubscriptions', path: '/api/push/subscriptions', fixtures: [read('client/push-subscription-list.json')], run: (api) => api.calls(destinationCalls).pushSubscriptions() },
  { name: 'pushTokens', path: '/api/push/tokens', fixtures: [read('client/push-token-list.json')], run: (api) => api.calls(destinationCalls).pushTokens() },
  { name: 'activity', path: `/api/orgs/${ORG}/teams/${TEAM}/activity`, fixtures: [read('client/activity.json'), read('activity.sample.json')], run: (api) => api.calls(activityCalls).activity(ORG, TEAM, '2026-11-23T00:00:00Z') },
  { name: 'orgHistory', path: `/api/orgs/${ORG}/history`, fixtures: [read('history.sample.json')], run: (api) => api.calls(historyCalls).orgHistory(ORG, {}) },
  { name: 'orgConvergence', path: `/api/orgs/${ORG}/convergence`, fixtures: [convergenceAt(ORG, new Date('2026-12-07T12:00:00Z')) as unknown as Node], run: (api) => api.calls(convergenceCalls).orgConvergence(ORG) },
  { name: 'orgMembers', path: `/api/orgs/${ORG}/members`, fixtures: [read('client/org-members.json'), read('client/org-members-in-units.json')], run: (api) => api.calls(membersCalls).orgMembers(ORG) },
  { name: 'waitingClaims', path: '/api/claims', fixtures: [{ claims: [WAITING_CLAIM] } as unknown as Node], run: (api) => api.calls(seatClaimsCalls).waitingClaims() },
  {
    name: 'claimLinkStatus',
    path: `/api/orgs/${ORG}/seats/${WAITING_CLAIM.seat}/claim-link-status`,
    fixtures: [{ state: 'none' }, { state: 'waiting', until: '2027-01-05T09:00:00Z' }, { state: 'used', until: '2027-01-07T09:00:00Z' }, { state: 'ended' }, { state: 'ended', until: '2026-12-01T12:00:00Z' }],
    run: (api) => api.calls(seatClaimsCalls).claimLinkStatus(ORG, WAITING_CLAIM.seat),
  },
  { name: 'outcomes', path: `/api/orgs/${ORG}/outcomes`, fixtures: [read('outcomes.sample.json')], run: (api) => api.calls(outcomesCalls).outcomes(ORG, 30) },
  { name: 'readings', path: `/api/orgs/${ORG}/outcomes/readings`, fixtures: [read('readings.sample.json')], run: (api) => api.calls(outcomesCalls).readings(ORG) },
  { name: 'unitReadings', path: `/api/orgs/${ORG}/units/product/readings`, fixtures: [unitReadingsAt(ORG, 'product') as unknown as Node], run: (api) => api.calls(outcomesCalls).unitReadings(ORG, 'product') },
  { name: 'orgTickets', path: `/api/orgs/${ORG}/tickets`, fixtures: [read('client/tickets.json')], run: (api) => api.calls(ticketsCalls).orgTickets(ORG) },
  { name: 'orgPermissions', path: `/api/orgs/${ORG}/permissions/agent/app-lead`, fixtures: [agentPermissions], run: (api) => api.calls(permissionsCalls).permissions(agentPermissions) },
  { name: 'metrics', path: '/api/metrics', fixtures: [read('metrics.sample.json')], run: (api) => api.calls(metricsCalls).metrics(7) },
]

/** The GET routes of the client that have no surface, each with why: a call whose answer is no wire read of its own. */
export const NOT_SURFACES: Readonly<Record<string, string>> = {
  'GET /api/session': 'read only to renew the write token; the token is the whole of what is taken from it',
  'GET /api/claim': 'the answer of a claim is the claim page’s own, in its own tests',
  'GET /api/orgs/{org}/outcomes/observations': 'the history of one number, read with the same reader family as `readings`',
}
