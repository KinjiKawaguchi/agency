import sample from '../../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { onlineManager } from '@tanstack/react-query'
import { cleanup, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import type { OrgChart } from '@/api/clientApi'
import { readTickets } from '@/api/ticketsAnswers'
import { createTestNode } from '@/test/testDevice'
import { TabProviders } from './TabProviders'
import { TasksView } from './TasksView'
import { loadTaskParts } from './parts'

beforeAll(() => loadTaskParts())

// Criteria for #1896, for the aim of a project: the property 狙い (Aim) of a project's detail names the KPI the team's plan says the project aims at, and the target the
// team's own unit has for that KPI (docs/protocol.md, "A unit's targets": an equality of ids, never a climb). The aim comes from the org definition (`GET /api/orgs/<org>`,
// `teams[].plan.aims[]`), the target and the KPI's label from the chart the page already read. The tests marked `it.skip` are unmet today (the property says the aim has
// no place yet): the pull request that closes #1896 turns them on and changes nothing else in them.

type ChartUnit = OrgChart['units'][number]
type Aim = { epic: string; kpi: string }
type Aims = Readonly<Record<string, readonly Aim[] | undefined>>
type Definition = 'pending' | 'fails' | 'failsUntilUp' | 'failsThenHangs' | { aims: Aims } | { raw: unknown }

const KPIS: NonNullable<OrgChart['kpis']> = [
  { id: 'activation', label: 'Activation', kind: 'product', unit: 'percent', goodWhen: 'higher' },
  { id: 'revenue', label: 'Monthly revenue', kind: 'business', unit: 'money', currency: 'JPY', goodWhen: 'higher' },
  { id: 'signups', label: 'Sign-ups', kind: 'product', unit: 'count', goodWhen: 'higher' },
]
const unit = (id: string, extra: Partial<ChartUnit> = {}): ChartUnit => ({ id, label: `Unit ${id}`, holds: { people: 0, agents: 0 }, ...extra })
/** The project of the sample (`app#10`) is answered for by the team `app`, whose unit sits under `top`. `top` has targets of its own, which are a reference to `app`. */
const CHART: OrgChart = {
  org: 'acme',
  label: 'Acme',
  version: 7,
  shape: 2,
  kpis: KPIS,
  members: [],
  units: [
    unit('top', { targets: [{ kpi: 'activation', value: '50', by: '2027-06-30' }, { kpi: 'revenue', value: '3000000', by: '2027-06-30' }] }),
    unit('app', { parent: 'top', team: { node: 'https://alice.example' }, targets: [{ kpi: 'activation', value: '41.5', by: '2027-03-31' }] }),
  ],
}

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const ALLOCATION = { newFeature: 40, improvement: 20, maintenance: 20, debt: 15, incident: 5 }
/** The org definition as the node serves it, each team under its unit's id, with a plan that holds `aims` for the teams that have some. */
const definitionOf = (aims: Aims) => ({
  org: 'acme',
  label: 'Acme',
  version: 7,
  people: [],
  kpis: KPIS,
  teams: Object.entries(aims).map(([id, held]) => ({
    id,
    label: `Unit ${id}`,
    department: null,
    node: 'https://alice.example',
    ...(held === undefined ? {} : { plan: { allocation: ALLOCATION, weeklyBudgetUsd: 200, ...(held.length === 0 ? {} : { aims: held }) } }),
  })),
})

const ONE_AIM: Aims = { app: [{ epic: 'app#10', kpi: 'activation' }] }

/** Whether the node of `failsUntilUp` answers the definition yet. */
interface NodeState {
  isUp: boolean
}

/** A node that answers the org definition as `definition` says: never, with a failure, with a failure until `node.isUp` and then `ONE_AIM` or never, or with these aims. */
function client(definition: Definition, node: NodeState) {
  const test = createTestNode({ moreOrgs: false, tickets: true })
  return createApiClient(async (request) => {
    if (new URL(request.url).pathname !== '/api/orgs/acme') return test.handle(request)
    if (definition === 'pending') return new Promise<Response>(() => undefined)
    if (definition === 'fails' || ((definition === 'failsUntilUp' || definition === 'failsThenHangs') && !node.isUp)) return json({ error: 'The definition could not be read.' }, 503)
    if (definition === 'failsThenHangs') return new Promise<Response>(() => undefined)
    if (definition === 'failsUntilUp') return json(definitionOf(ONE_AIM))
    return json('raw' in definition ? definition.raw : definitionOf(definition.aims))
  })
}

interface Shown {
  chart?: OrgChart
  locale?: 'en' | 'ja'
  /** The unit whose page the tab is on: `top`, above the team's unit, unless said. */
  page?: string
}

/** Opens the detail of the sample's project and gives the property 狙い (Aim). */
async function aimOf(definition: Definition, { chart = CHART, locale = 'en', page = 'top' }: Shown = {}) {
  const user = userEvent.setup()
  const node: NodeState = { isUp: false }
  render(
    <TabProviders client={client(definition, node)} locale={locale}>
      <TasksView chart={chart} unit={page} answer={readTickets(sample)} />
    </TabProviders>,
  )
  await user.click(screen.getByRole('button', { name: locale === 'en' ? 'Projects 1' : 'プロジェクト 1' }))
  await user.click(screen.getByRole('button', { name: /Sign in with a passkey/ }))
  const properties = screen.getByRole('complementary', { name: locale === 'en' ? 'Properties' : '性質' })
  // A property is a name (`dt`) and what it says (`dd`) beside it.
  const value = within(properties).getByText(locale === 'en' ? 'Aim' : '狙い').nextElementSibling as HTMLElement
  return Object.assign(within(value), { value, node, user })
}

const NONE = 'This project has no aim yet.'
const FAILED = 'Could not read the aim: The node could not answer just now. Try again in a moment.'
/** What the property says of a KPI the team's own unit has no target for, on the page of a unit above it, which names the team's unit. */
const NO_TARGET = 'Unit app has no target for this KPI.'

describe('the aim of a project', () => {
  it('names the KPI it aims at and the target its team’s own unit has for it, in the words of the targets tab (#1896)', async () => {
    const aim = await aimOf({ aims: { app: [{ epic: 'app#10', kpi: 'activation' }] } })
    expect(await aim.findByText('Activation')).toBeInTheDocument()
    expect(aim.getByText('Target 41.5%, by Mar 31, 2027')).toBeInTheDocument()
    expect(aim.queryByText(NONE)).not.toBeInTheDocument()
  })

  it('names the KPI alone where only a unit above has a target for it: that target is a reference, not the project’s (#1896)', async () => {
    const aim = await aimOf({ aims: { app: [{ epic: 'app#10', kpi: 'revenue' }] } })
    expect(await aim.findByText('Monthly revenue')).toBeInTheDocument()
    expect(aim.getByText(NO_TARGET)).toBeInTheDocument()
    expect(aim.queryByText(/^Target /)).not.toBeInTheDocument()
    expect(aim.queryByText(/3,000,000/)).not.toBeInTheDocument()
  })

  it('lists every aim of the project, in the order of the plan, and none of another project (#1896)', async () => {
    const aim = await aimOf({ aims: { app: [{ epic: 'app#10', kpi: 'signups' }, { epic: 'app#11', kpi: 'revenue' }, { epic: 'app#10', kpi: 'activation' }] } })
    const signups = await aim.findByText('Sign-ups')
    const activation = aim.getByText('Activation')
    expect(signups.compareDocumentPosition(activation) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(aim.queryByText('Monthly revenue')).not.toBeInTheDocument()
    expect(aim.getByText(NO_TARGET)).toBeInTheDocument()
    expect(aim.getByText('Target 41.5%, by Mar 31, 2027')).toBeInTheDocument()
  })

  it('finds the link by ids only: the aims of another team, and the targets of a unit that only bears the team’s name, are not the project’s (#1896)', async () => {
    // The unit `twin` is labelled like the team's own unit and has a target for the KPI; the team's own unit has none for it.
    const chart: OrgChart = { ...CHART, units: [...CHART.units, unit('twin', { label: 'Unit app', targets: [{ kpi: 'signups', value: '1200', by: '2027-01-31' }] })] }
    const aim = await aimOf({ aims: { web: [{ epic: 'app#10', kpi: 'revenue' }], app: [{ epic: 'app#10', kpi: 'signups' }] } }, { chart })
    expect(await aim.findByText('Sign-ups')).toBeInTheDocument()
    expect(aim.getByText(NO_TARGET)).toBeInTheDocument()
    expect(aim.queryByText(/^Target /)).not.toBeInTheDocument()
    expect(aim.queryByText('Monthly revenue')).not.toBeInTheDocument()
  })

  it('compares the project’s reference as text, whole: an aim at a reference that only starts like it is not the project’s (#1896)', async () => {
    const aim = await aimOf({ aims: { app: [{ epic: 'app#1', kpi: 'activation' }, { epic: 'app#100', kpi: 'signups' }, { epic: 'App#10', kpi: 'revenue' }] } })
    expect(await aim.findByText(NONE)).toBeInTheDocument()
    expect(aim.queryByText('Activation')).not.toBeInTheDocument()
  })

  it('says the project has no aim when the team’s plan names none for it, and when the team has no plan (#1896)', async () => {
    expect(await (await aimOf({ aims: { app: [] } })).findByText(NONE)).toBeInTheDocument()
    cleanup()
    expect(await (await aimOf({ aims: { app: undefined } })).findByText(NONE)).toBeInTheDocument()
    cleanup()
    expect(await (await aimOf({ aims: {} })).findByText(NONE)).toBeInTheDocument()
  })

  it('says “this unit” of the team’s own unit when the page is that unit’s (#1896)', async () => {
    const aim = await aimOf({ aims: { app: [{ epic: 'app#10', kpi: 'revenue' }] } }, { page: 'app' })
    expect(await aim.findByText('This unit has no target for this KPI.')).toBeInTheDocument()
    expect(aim.queryByText(NO_TARGET)).not.toBeInTheDocument()
  })

  it('names a KPI the chart does not list by its id, with no target, rather than leaving the aim out (#1896)', async () => {
    const aim = await aimOf({ aims: { app: [{ epic: 'app#10', kpi: 'churn' }] } })
    expect(await aim.findByText('churn')).toBeInTheDocument()
    expect(aim.queryByText(NONE)).not.toBeInTheDocument()
    expect(aim.queryByText(/^Target /)).not.toBeInTheDocument()
    expect(aim.queryByText(/has no target/)).not.toBeInTheDocument()
  })
})

describe('the aim of a project at a KPI no unit has a target for', () => {
  it('names the KPI by its label and says the unit has no target, as the node draws the chart: only the KPIs a target names are on it (#1896)', async () => {
    // docs/protocol.md, "The chart": `kpis` lists the KPIs that a target of the chart names. `signups` has no target anywhere, so the chart does not list it; the definition does.
    const chart: OrgChart = { ...CHART, kpis: KPIS.filter((kpi) => kpi.id !== 'signups') }
    const aim = await aimOf({ aims: { app: [{ epic: 'app#10', kpi: 'signups' }] } }, { chart })
    expect(await aim.findByText('Sign-ups')).toBeInTheDocument()
    expect(aim.getByText(NO_TARGET)).toBeInTheDocument()
  })
})

describe('the aim of a project before and without an answer', () => {
  it('is a loading bar while the definition is read, and says neither that there is no aim nor that the read failed (#1896)', async () => {
    const aim = await aimOf('pending')
    expect(aim.value.querySelector('[aria-busy="true"]')).not.toBeNull()
    expect(aim.queryByText(NONE)).not.toBeInTheDocument()
    expect(aim.queryByText(FAILED)).not.toBeInTheDocument()
  })

  it('says the aim could not be read, with the node’s reason, as an alert, and never that there is none (#1896)', async () => {
    const aim = await aimOf('fails')
    expect(await aim.findByRole('alert')).toHaveTextContent(FAILED)
    expect(aim.getByRole('button', { name: 'Read again' })).toBeInTheDocument()
    expect(aim.queryByText(NONE)).not.toBeInTheDocument()
  })

  it('says the aim could not be read when the node answers a definition that is not one, as it does for a node that could not answer (agency#2308)', async () => {
    for (const raw of [{}, { people: [], teams: 'none' }, { people: [], teams: [{ id: 'app', plan: { allocation: {}, aims: 3 } }] }, { people: [], teams: [], kpis: 'none' }, null, 'text']) {
      const aim = await aimOf({ raw })
      expect(await aim.findByRole('alert')).toHaveTextContent(FAILED)
      expect(aim.queryByText(NONE)).not.toBeInTheDocument()
      cleanup()
    }
  })

  it('reads the definition again when asked, and then shows the aim (#1896)', async () => {
    const aim = await aimOf('failsUntilUp')
    const again = await aim.findByRole('button', { name: 'Read again' })
    aim.node.isUp = true
    await aim.user.click(again)
    expect(await aim.findByText('Target 41.5%, by Mar 31, 2027')).toBeInTheDocument()
    expect(aim.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('is a bar again, and no longer the failure, while it reads again (#1896)', async () => {
    const aim = await aimOf('failsThenHangs')
    const again = await aim.findByRole('button', { name: 'Read again' })
    aim.node.isUp = true
    await aim.user.click(again)
    await waitFor(() => expect(aim.queryByRole('alert')).not.toBeInTheDocument())
    expect(aim.value.querySelector('[aria-busy="true"]')).not.toBeNull()
    expect(aim.queryByText(NONE)).not.toBeInTheDocument()
  })

  it('is a bar, and not a failure, while the browser is offline and the read waits for it (#1896)', async () => {
    onlineManager.setOnline(false)
    try {
      const aim = await aimOf({ aims: ONE_AIM })
      expect(aim.value.querySelector('[aria-busy="true"]')).not.toBeNull()
      expect(aim.queryByRole('alert')).not.toBeInTheDocument()
      expect(aim.queryByText(NONE)).not.toBeInTheDocument()
    } finally {
      onlineManager.setOnline(true)
    }
  })
})

describe('the aim of a project in Japanese', () => {
  it('says the target and that a unit has none, in the words of the targets tab (#1896)', async () => {
    const above = await aimOf({ aims: { app: [{ epic: 'app#10', kpi: 'activation' }, { epic: 'app#10', kpi: 'revenue' }] } }, { locale: 'ja' })
    expect(await above.findByText('目標 41.5%（2027年3月31日まで）')).toBeInTheDocument()
    expect(above.getByText('Unit appには、この KPI の目標がありません。')).toBeInTheDocument()
    cleanup()
    const own = await aimOf({ aims: { app: [{ epic: 'app#10', kpi: 'revenue' }] } }, { locale: 'ja', page: 'app' })
    expect(await own.findByText('この KPI の、このチームの目標は、まだありません。')).toBeInTheDocument()
  })

  it('says that there is no aim, and that it could not be read with a way to read it again (#1896)', async () => {
    expect(await (await aimOf({ aims: { app: [] } }, { locale: 'ja' })).findByText('このプロジェクトの狙いはまだありません。')).toBeInTheDocument()
    cleanup()
    const failed = await aimOf('fails', { locale: 'ja' })
    expect(await failed.findByRole('alert')).toHaveTextContent('狙いを読めませんでした: ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。')
    expect(failed.queryByText(/The definition could not be read/)).toBeNull()
    expect(failed.getByRole('button', { name: 'もう一度読み込む' })).toBeInTheDocument()
  })
})
