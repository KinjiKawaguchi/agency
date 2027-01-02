import type { ChangeOutcome, HistoryChange } from './clientApi'
import { readChangeDetails } from './changeFields'
import { MalformedAnswer } from './malformedAnswer'

const BOB = { id: 'bob', name: 'Bob' }
type OutcomeName = ChangeOutcome extends infer One ? (One extends unknown ? keyof One & string : never) : never

/** Values of each outcome that the protocol has: one added to it is a compile error here until it stands in the list. */
const OUTCOMES: { readonly [Name in OutcomeName]: readonly unknown[] } = {
  weeklyBudgetUsd: [0, 50],
  unit: ['Web', ''],
  inUnit: [BOB, { id: 'web' }],
  node: ['Lab'],
  role: ['member', 'answerer'],
  root: ['newKey', 'recoveryStarted', 'recoveryCancelled'],
  account: ['bob-at-home'],
  step: ['movedToUnits', 'noHead', 'shownToTeams'],
  name: ['App', ''],
  head: [BOB, { id: 'bob' }],
  owner: [BOB],
  addedBy: [BOB],
  talkCustody: [['hardware', 'browser'], []],
  takes: [BOB],
  givesUp: [BOB],
  nodeProof: ['warn', 'require'],
  nodeProofChanged: ['warn'],
  keyTerms: [
    [{ account: 'bob' }, { pairingCode: '7KQ2-M9XD-4TRB' }, { mostUnits: 0 }, { mostAgents: 5 }, { under: BOB }],
    [{ reach: { wholeSubtree: false, units: [{ id: 'web' }], agents: [BOB] } }, { externals: [] }, { weeklyBudgetsUsd: 500 }, { until: '2027-06-30' }],
    [{ versionsPerHour: 10 }, { versionsPerDay: 20 }, { removalsPerVersion: 5 }, { removalsPerHour: 20 }, { without: 'versionsPerDay' }],
  ],
  keys: [2],
  job: ['Draws screens'],
  runsOn: [{ product: 'Claude Code' }, { product: 'Claude Code', model: 'Opus', effort: 'high' }],
  workingSections: [['alerts', 'staffing']],
  runtime: ['tmux'],
  sevenDayThreshold: [80],
  fundingReader: [BOB],
  fundingReaderKey: [BOB],
  noFundingReader: [BOB],
  proofKey: ['aa'],
  noProofKey: ['aa'],
  custody: ['file'],
  addedAt: ['2026-12-01T00:00:00Z'],
  answeredBy: [[BOB, { id: 'dan' }]],
  plannedWeeklyBudgetUsd: [80],
  plannedShares: [{ newFeature: 50, improvement: 20, maintenance: 15, debt: 10, incident: 5 }],
  aim: [{ epic: 'app#1', kpi: { id: 'speed', name: 'Page speed' } }],
  noAim: [{ epic: 'app#1', kpi: { id: 'speed' } }],
  kpiKind: ['business', 'product'],
  kpiUnit: [{ unit: 'money', currency: 'USD' }, { unit: 'percent' }, { unit: 'count' }, { unit: 'ratio' }, { unit: 'seconds' }],
  goodWhen: ['higher', 'lower'],
  target: [{ kpi: { id: 'speed' }, value: '3', by: '2026-12-31' }],
  noTarget: [{ id: 'speed', name: 'Page speed' }],
  takesPart: [{ participant: 'scout', kind: 'agent', knownAs: BOB }, { participant: 'scout', knownAs: BOB }],
  takesNoPart: ['scout'],
}

const TEAM = { kind: 'changed', about: 'team', id: 'app', name: 'App' } as const
const read = (more: object): HistoryChange | undefined => readChangeDetails([{ ...TEAM, ...more }], 1)[0]
const hidden = String.fromCodePoint(0x202e)

describe('the fields of a change', () => {
  it.each(Object.entries(OUTCOMES).flatMap(([name, values]) => values.map((value) => [name, value] as const)))('reads what a thing became, and what it was: %s %j', (name, value) => {
    for (const field of ['became', 'was']) {
      const given = { ...TEAM, [field]: { [name]: value }, saysAll: true }
      expect(read(given)).toEqual(given)
    }
  })

  it('reads the agent of a key with its name, and without one', () => {
    for (const agent of [BOB, { id: 'bob' }]) expect(read({ agent, saysAll: true })).toEqual({ ...TEAM, agent, saysAll: true })
  })

  it('makes each text printable, however deep it stands', () => {
    const name = `Bo${hidden}b`
    expect(read({ became: { answeredBy: [{ id: 'bob', name }] } })?.became).toEqual({ answeredBy: [{ id: 'bob', name: 'Bo?b' }] })
    expect(read({ became: { target: { kpi: { id: 'speed', name }, value: name, by: name } } })?.became).toEqual({ target: { kpi: { id: 'speed', name: 'Bo?b' }, value: 'Bo?b', by: 'Bo?b' } })
    expect(read({ agent: { id: 'bob', name } })?.agent).toEqual({ id: 'bob', name: 'Bo?b' })
    expect(read({ was: { job: name } })?.was).toEqual({ job: 'Bo?b' })
  })

  it.each([
    ['a word', { step: 'paused' }],
    ['a word in a list', { talkCustody: ['browser', 'cloud'] }],
    ['a term of a key', { keyTerms: [{ mostUnits: 1 }, { mostSeats: 1 }] }],
    ['a part of a value', { target: { kpi: { id: 'speed' }, value: '3', by: '2026-12-31', every: 'week' } }],
    ['a part of a name', { head: { id: 'bob', title: 'Dr' } }],
    ['the kind of a participant', { takesPart: { participant: 'scout', kind: 'robot', knownAs: BOB } }],
    ['the unit of a KPI', { kpiUnit: { unit: 'grams' } }],
    ['a value', { colour: 'red' }],
    ['no value', {}],
  ])('leaves out whole what holds %s that came after this app, and then does not take the fields for all of the sentence', (_what, later) => {
    for (const field of ['became', 'was']) expect(read({ [field]: later, saysAll: true })).toEqual({ ...TEAM, saysAll: false })
  })

  it('does not take the fields for all of the sentence beside a field that came after this app', () => {
    expect(read({ colour: 'red', saysAll: true })).toEqual({ ...TEAM, saysAll: false })
    expect(read({ agent: { id: 'bob', title: 'Dr' }, saysAll: true })).toEqual({ ...TEAM, saysAll: false })
    expect(read({ colour: 'red' })).toEqual(TEAM)
  })

  it.each([
    ['a name without its id', { became: { head: { name: 'Bob' } } }],
    ['an empty id', { became: { head: { id: '' } } }],
    ['a name that is not text', { became: { head: { id: 'bob', name: 7 } } }],
    ['a list that is none', { became: { answeredBy: BOB } }],
    ['a number below nothing', { became: { keys: -1 } }],
    ['a flag that is a word', { became: { keyTerms: [{ reach: { wholeSubtree: 'yes', units: [], agents: [] } }] } }],
    ['a term of two values', { became: { keyTerms: [{ mostUnits: 1, mostAgents: 1 }] } }],
    ['money without its currency', { became: { kpiUnit: { unit: 'money' } } }],
    ['a currency of what is no money', { became: { kpiUnit: { unit: 'count', currency: 'USD' } } }],
    ['shares with one missing', { became: { plannedShares: { newFeature: 100 } } }],
    ['what it was as text', { was: 'App' }],
    ['an agent as text', { agent: 'scout' }],
  ])('refuses %s', (_what, more) => {
    expect(() => read(more)).toThrow(MalformedAnswer)
  })

  it('refuses fields that do not pair with the sentences', () => {
    for (const details of [undefined, {}, [], [TEAM, TEAM], ['App']]) expect(() => readChangeDetails(details, 1)).toThrow(MalformedAnswer)
  })
})
