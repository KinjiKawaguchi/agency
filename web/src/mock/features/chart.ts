import type { DraftBase } from '../../../../bindings/DraftBase.ts'
import sample from '../../../../testdata/orgchart.sample.json' with { type: 'json' }
import type { ChartMember, ChartUnit, OrgChart } from '../../api/clientApi.ts'
import { failure, json, type MockFeature } from './feature.ts'

/** The chart of people and agents (`GET /api/orgs/{org}/chart`) that a node with the capability `orgChart` serves to its owner. */
export interface ChartOptions {
  /**
   * `sample` is the node's own sample (`testdata/orgchart.sample.json`) for Acme, with a small chart for each org that `moreOrgs` adds; `large` is an
   * Acme of many units and agents, to look at folding; `partial` is `sample` with the Club's chart refused (403, which a read does not try again), as a node that gives one org's chart and not another's.
   * Otherwise the route answers 404, as a node without it.
   */
  chart?: ChartMode
}

/**
 * What the mock node's charts are. `goals` is the sample with the KPIs of the owner's numbers and targets for some units, as a node whose org has stated targets answers. Every one but the last two (and `goals`) says the org is in units (`shape` 2). `shape1` is the sample's chart with `shape` 1, `shape3` the same with a shape of a later release, as a node says it for an org
 * written with departments and teams; `noShape` is the same with no `shape` at all, as a node that does not say it answers.
 */
export type ChartMode = 'sample' | 'large' | 'partial' | 'shape1' | 'shape3' | 'noShape' | 'goals'

const PATH = /^\/api\/orgs\/([^/]+)\/(chart|draft)$/

/** An org of `departments` departments, each with `teams` teams of `agents` agents and a lead, worked out as the node works a chart out: who reports to whom, what each unit holds and what waits in it. */
export function largeChart(departments = 5, teams = 4, agents = 4): OrgChart {
  const units: Array<Omit<ChartUnit, 'holds' | 'waiting'>> = [{ id: 'product', label: 'Product', head: 'alice' }]
  const members: Array<Omit<ChartMember, 'heads' | 'reportsTo'>> = [{ id: 'alice', label: 'Alice', kind: 'person', unit: 'product' }]
  for (let department = 1; department <= departments; department += 1) {
    const dept = `dept-${department}`
    units.push({ id: dept, label: `Department ${department}`, parent: 'product', head: `${dept}-head` })
    members.push({ id: `${dept}-head`, label: `Head ${department}`, kind: 'agent', unit: dept })
    for (let team = 1; team <= teams; team += 1) {
      const id = `${dept}-team-${team}`
      units.push({ id, label: `Team ${department}.${team}`, parent: dept, head: `${id}-lead`, team: { node: 'https://node.example.com' } })
      members.push({ id: `${id}-lead`, label: `Lead ${department}.${team}`, kind: 'agent', unit: id })
      for (let agent = 1; agent <= agents; agent += 1) members.push({ id: `${id}-agent-${agent}`, label: `Agent ${department}.${team}.${agent}`, kind: 'agent', unit: id })
    }
  }
  const parentOf = new Map(units.map((unit) => [unit.id, unit.parent]))
  const headOf = new Map(units.flatMap((unit) => (unit.head === undefined ? [] : [[unit.id, unit.head] as const])))
  const above = (unit: string | undefined): string => {
    for (let at = unit === undefined ? undefined : parentOf.get(unit); at !== undefined; at = parentOf.get(at)) {
      const head = headOf.get(at)
      if (head !== undefined) return head
    }
    return 'alice'
  }
  const sitsIn = (unit: string): ChartMember[] => members.filter((member) => member.unit === unit).map((member) => ({ ...member, heads: [], ...(headOf.get(unit) === member.id ? {} : { reportsTo: headOf.get(unit) ?? above(unit) }) }))
  const drawn: ChartMember[] = units.flatMap((unit) => sitsIn(unit.id)).map((member) => {
    const heads = units.filter((unit) => unit.head === member.id).map((unit) => unit.id)
    const isHead = heads.includes(member.unit ?? '')
    return { ...member, heads, ...(member.id === 'alice' ? {} : isHead ? { reportsTo: above(member.unit) } : {}) }
  })
  const within = (unit: string): string[] => [unit, ...units.filter((other) => other.parent === unit).flatMap((other) => within(other.id))]
  const counted = units.map((unit): ChartUnit => {
    const inside = new Set(within(unit.id))
    const here = drawn.filter((member) => member.unit !== undefined && inside.has(member.unit))
    const waiting = units.filter((other) => inside.has(other.id) && other.team !== undefined).length
    return { ...unit, holds: { people: here.filter((member) => member.kind === 'person').length, agents: here.filter((member) => member.kind === 'agent').length }, waiting }
  })
  return { org: 'acme', label: 'Acme', version: 1, head: 'alice', units: counted, members: drawn }
}

const unit = (id: string, label: string, head: string | undefined, holds: ChartUnit['holds'], waiting?: number): ChartUnit => ({
  id,
  label,
  ...(head === undefined ? {} : { head }),
  team: { node: 'https://node.example.com' },
  holds,
  ...(waiting === undefined ? {} : { waiting }),
})
const member = (id: string, label: string, kind: ChartMember['kind'], at: { unit?: string; reportsTo?: string; heads?: string[] } = {}): ChartMember => ({
  id,
  label,
  kind,
  ...(at.unit === undefined ? {} : { unit: at.unit }),
  ...(at.reportsTo === undefined ? {} : { reportsTo: at.reportsTo }),
  heads: at.heads ?? [],
})

/** The small charts of the orgs that `moreOrgs` adds (Lab and Club), each as the node would work it out. */
const MORE_CHARTS: Readonly<Record<string, OrgChart>> = {
  lab: {
    org: 'lab',
    label: 'Lab',
    version: 3,
    head: 'lena',
    units: [unit('research', 'Research', 'rhea', { people: 1, agents: 1 }, 1), unit('notebook', 'Notebook', 'nico', { people: 0, agents: 1 }, 1)],
    members: [
      member('lena', 'Lena', 'person', { heads: [] }),
      member('rhea', 'Rhea', 'agent', { unit: 'research', reportsTo: 'lena', heads: ['research'] }),
      member('ray', 'Ray', 'person', { unit: 'research', reportsTo: 'rhea' }),
      member('nico', 'Nico', 'agent', { unit: 'notebook', reportsTo: 'lena', heads: ['notebook'] }),
    ],
  },
  club: {
    org: 'club',
    label: 'Club',
    version: 5,
    head: 'clara',
    units: [unit('garden', 'Garden', 'gus', { people: 1, agents: 2 }, 0), unit('shop', 'Shop', undefined, { people: 0, agents: 0 })],
    members: [
      member('clara', 'Clara', 'person'),
      member('gus', 'Gus', 'agent', { unit: 'garden', reportsTo: 'clara', heads: ['garden'] }),
      member('gwen', 'Gwen', 'agent', { unit: 'garden', reportsTo: 'gus' }),
      member('gil', 'Gil', 'person', { unit: 'garden', reportsTo: 'gus' }),
    ],
  },
}

/** The sample's units with the targets an org that has stated some would have: a unit's own, and a unit below that has none of its own for a KPI an upper unit has one for. */
const GOAL_KPIS: NonNullable<OrgChart['kpis']> = [
  { id: 'revenue', label: 'Monthly revenue', kind: 'business', unit: 'money', currency: 'JPY', goodWhen: 'higher' },
  { id: 'activation', label: 'Activation', kind: 'product', unit: 'percent', goodWhen: 'higher' },
  { id: 'lead-time', label: 'Lead time of a feature', kind: 'product', unit: 'seconds', goodWhen: 'lower' },
]
const GOAL_TARGETS: Readonly<Record<string, NonNullable<ChartUnit['targets']>>> = {
  product: [
    { kpi: 'revenue', value: '5000000', by: '2027-06-30' },
    { kpi: 'activation', value: '50', by: '2027-06-30' },
  ],
  dev: [{ kpi: 'lead-time', value: '172800', by: '2027-03-31' }],
  app: [{ kpi: 'activation', value: '41.5', by: '2027-03-31' }],
}

function withGoals(chart: OrgChart): OrgChart {
  return { ...chart, kpis: GOAL_KPIS, units: chart.units.map((unit) => (GOAL_TARGETS[unit.id] === undefined ? unit : { ...unit, targets: GOAL_TARGETS[unit.id] })) }
}

/** The chart of an org as the node would answer it, or nothing for an org the mock does not describe. */
export function chartOf(org: string, which: ChartMode): OrgChart | undefined {
  const chart = org === sample.org ? (which === 'large' ? largeChart() : (sample as OrgChart)) : MORE_CHARTS[org]
  if (chart === undefined) return undefined
  const { shape: _said, ...unsaid } = which === 'goals' && org === sample.org ? withGoals(chart) : chart
  return which === 'noShape' ? unsaid : { ...unsaid, shape: which === 'shape1' ? 1 : which === 'shape3' ? 3 : 2 }
}

// Synthetic data for the mock node only. A real chart omits parts of the definition and cannot supply a base.
function sampleBase(chart: OrgChart): DraftBase {
  const body = (item: { id: string; label: string; unit?: string }) =>
    ({ id: item.id, label: item.label, ...(item.unit === undefined ? {} : { unit: item.unit }) })
  return {
    digest: 'a'.repeat(64),
    definition: {
      org: chart.org, label: chart.label, shape: 2, version: chart.version, at: '2026-01-01T00:00:00Z',
      prev: null, revoked: [], departments: [], teams: [], root: { account: 'root', publicKey: 'sample' },
      units: chart.units.map(({ id, label, parent, head, team }) => ({
        id, label, ...(parent === undefined ? {} : { parent }), ...(head === undefined ? {} : { head }),
        ...(team === undefined ? {} : { team: { node: team.node } }),
      })),
      people: chart.members.filter((one) => one.kind === 'person').map((one) => ({ ...body(one), role: 'member', department: null, account: one.id })),
      agents: chart.members.filter((one) => one.kind === 'agent').map(body),
      ...(chart.seats === undefined ? {} : { seats: chart.seats.map(body) }),
    },
  }
}

export const chartFeature: MockFeature<ChartOptions, ChartOptions> = {
  capability: 'orgChart',
  select: ({ chart }) =>
    chart === undefined
      ? undefined
      : (request, url) => {
          const matched = PATH.exec(url.pathname)
          if (matched === null || request.method !== 'GET') return undefined
          const org = matched[1] ?? ''
          if (chart === 'partial' && org === 'club') return failure(403, 'The node does not give the chart of this org to this viewer.')
          const answer = chartOf(org, chart)
          return answer === undefined ? failure(404, 'No such organization.') : json(matched[2] === 'draft' ? sampleBase(answer) : answer)
        },
  isOwnerRoute: (pathname) => PATH.test(pathname),
  fromQuery: (query) => {
    const asked = query?.get('chart')
    return asked === '1' ? { chart: 'sample' } : asked === 'large' || asked === 'partial' || asked === 'shape1' || asked === 'shape3' || asked === 'noShape' || asked === 'goals' ? { chart: asked } : {}
  },
  toQuery: ({ chart }) => (chart === undefined ? [] : [['chart', chart === 'sample' ? '1' : chart]]),
}
