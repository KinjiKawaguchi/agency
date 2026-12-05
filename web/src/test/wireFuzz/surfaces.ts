import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import type { ApiClient } from '../../api/client'
import { checked } from '../../api/calls/transport'
import { at } from '../../api/routes'
import { fundingFor } from '../../units/tabs/budget/funding'
import { readFunding } from '../../units/tabs/budget/fundingAnswers'
import { readUnitBudgets } from '../../units/tabs/budget/unitBudgetAnswers'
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
  { name: 'devices', path: '/api/devices', fixtures: [read('client/device-list.json'), read('client/device-list-p256.json')], run: (api) => api.devices() },
  { name: 'orgChart', path: `/api/orgs/${ORG}/chart`, fixtures: [read('client/org-chart.json'), read('client/org-chart-in-units.json'), read('orgchart.sample.json')], run: (api) => api.orgChart(ORG) },
  { name: 'budget', path: `/api/orgs/${ORG}/teams/${TEAM}/budget`, fixtures: [read('budget.sample.json')], run: (api) => api.budget(ORG, TEAM) },
  { name: 'conversations', path: '/api/conversations', fixtures: [read('conversation-list.sample.json')], run: (api) => api.conversations() },
  {
    name: 'conversation',
    path: `/api/orgs/${ORG}/teams/${TEAM}/conversations/lead`,
    fixtures: [read('conversation.client.sample.json')],
    run: (api) => api.conversation(ORG, TEAM, 'lead'),
  },
  { name: 'usage', path: `/api/orgs/${ORG}/teams/${TEAM}/usage`, fixtures: [read('client/usage.json'), read('tokenusage.sample.json')], run: (api) => api.usage(ORG, TEAM, 7) },
  { name: 'claimState', path: '/api/claim', fixtures: [{ state: 'waiting', seat: 'Frontend', org: 'acme', pairingCode: '123456' }, { state: 'in', seat: 'Frontend', org: 'acme', pairingCode: '123456' }], run: (api) => api.claimState() },
  {
    name: 'numberHistory',
    path: `/api/orgs/${ORG}/outcomes/observations`,
    fixtures: [[{ kpi: 'revenue', date: '2026-11-24', value: 12.5, source: { kind: 'manual' }, enteredAt: '2026-11-24T10:00:00Z', enteredBy: 'alice', note: 'a note' }, { kpi: 'revenue', date: '2026-11-23', value: 10, source: { kind: 'import' }, enteredAt: '2026-11-23T10:00:00Z', enteredBy: 'bob' }]],
    run: (api) => api.numberHistory(ORG, 'revenue', 20),
  },
  {
    name: 'unitBudgets',
    path: `/api/orgs/${ORG}/budget`,
    fixtures: [read('unitbudgets.sample.json')],
    run: (api) => api.calls(({ get }) => get<unknown>(at('GET /api/orgs/{org}/budget', { org: ORG }))).then(checked((value: unknown) => readUnitBudgets(value, ORG))),
  },
  { name: 'funding', path: '/api/funding', fixtures: [(read('progress.sample.json') as unknown as { funding: Node }).funding], run: (api) => api.calls(({ get }) => get<unknown>(at('GET /api/funding'))).then(checked(readFunding)) },
  { name: 'progress', path: `/api/orgs/${ORG}/progress`, fixtures: [read('progress.sample.json')], run: (api) => fundingFor(api, ORG) },
  { name: 'plugins', path: '/api/plugins', fixtures: [(read('plugins.sample.json') as unknown as { list: Node }).list], run: (api) => api.plugins() },
  { name: 'vapidKey', path: '/api/push/vapid', fixtures: [read('client/push-vapid.json')], run: (api) => api.vapidKey() },
  { name: 'pushSubscriptions', path: '/api/push/subscriptions', fixtures: [read('client/push-subscription-list.json')], run: (api) => api.pushSubscriptions() },
  { name: 'pushTokens', path: '/api/push/tokens', fixtures: [read('client/push-token-list.json')], run: (api) => api.pushTokens() },
  { name: 'activity', path: `/api/orgs/${ORG}/teams/${TEAM}/activity`, fixtures: [read('client/activity.json'), read('activity.sample.json')], run: (api) => api.activity(ORG, TEAM, '2026-11-23T00:00:00Z') },
  { name: 'evaluation', path: `/api/orgs/${ORG}/evaluation`, fixtures: [read('client/evaluation.json'), read('evaluation.sample.json')], run: (api) => api.evaluation(ORG, 30) },
  { name: 'effort', path: `/api/orgs/${ORG}/effort`, fixtures: [read('effort.sample.json')], run: (api) => api.effort(ORG, 30) },
  { name: 'orgHistory', path: `/api/orgs/${ORG}/history`, fixtures: [read('history.sample.json')], run: (api) => api.orgHistory(ORG, {}) },
  { name: 'orgMembers', path: `/api/orgs/${ORG}/members`, fixtures: [read('client/org-members.json'), read('client/org-members-in-units.json')], run: (api) => api.orgMembers(ORG) },
  { name: 'outcomes', path: `/api/orgs/${ORG}/outcomes`, fixtures: [read('outcomes.sample.json')], run: (api) => api.outcomes(ORG, 30) },
  { name: 'readings', path: `/api/orgs/${ORG}/outcomes/readings`, fixtures: [read('readings.sample.json')], run: (api) => api.readings(ORG) },
  { name: 'orgTickets', path: `/api/orgs/${ORG}/tickets`, fixtures: [read('client/tickets.json')], run: (api) => api.orgTickets(ORG) },
  { name: 'metrics', path: '/api/metrics', fixtures: [read('metrics.sample.json')], run: (api) => api.metrics(7) },
]

/** The GET routes of the client that have no surface, each with why: a call whose answer is no wire read of its own. */
export const NOT_SURFACES: Readonly<Record<string, string>> = {
  'GET /api/session': 'read only to renew the write token; the token is the whole of what is taken from it',
  'GET /api/claim': 'the answer of a claim is the claim page’s own, in its own tests',
  'GET /api/orgs/{org}/outcomes/observations': 'the history of one number, read with the same reader family as `readings`',
}
