import { focusManager, onlineManager, QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { I18nProvider } from '@/i18n'
import { currentQueryClient, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import GoalTab from './GoalTab'

const NOW = new Date('2026-11-24T12:00:00Z')
beforeEach(() => vi.useFakeTimers({ toFake: ['Date'], shouldAdvanceTime: true, now: NOW }))
afterEach(() => vi.useRealTimers())

const open = (unit: string, options: Parameters<typeof createTestNode>[0] = {}, locale: 'en' | 'ja' = 'en') => {
  const node = createTestNode({ chart: 'goals', now: NOW, ...options })
  return renderApp({ path: `/org/acme/${unit}?tab=goal`, locale, node, client: createApiClient((request) => node.handle(request)), enrolled: true })
}
// The page draws a tab once its access answers are in, which takes longer than one second on a loaded machine.
const card = async (name: string) => within(await screen.findByRole('article', { name }, { timeout: 5000 }))

it('shows a unit’s own target in its KPI’s unit, with the year of its deadline', async () => {
  open('app')
  const activation = await card('Activation')
  expect(activation.getByText('Target 41.5%, by Mar 31, 2027')).toBeInTheDocument()
})

it('reads the numbers a few times, not again and again, for a viewer the node refuses them to', async () => {
  const node = createTestNode({ chart: 'goals', now: NOW })
  let reads = 0
  const client = createApiClient((request) => {
    if (new URL(request.url).pathname === '/api/orgs/acme/outcomes') reads += 1
    return node.handle(request)
  })
  renderApp({ path: '/org/acme/app?tab=goal', node, client, enrolled: true })
  await card('Activation')
  await new Promise((resolve) => setTimeout(resolve, 1500))
  await waitFor(() => expect(reads).toBeGreaterThan(0))
  expect(reads, 'a refused read is not asked again every time the tab and the page trade places').toBeLessThanOrEqual(12)
})

it('does not ask a viewer the node refuses the numbers to again when the window comes back', async () => {
  const node = createTestNode({ chart: 'goals', now: NOW })
  let reads = 0
  const client = createApiClient((request) => {
    if (new URL(request.url).pathname === '/api/orgs/acme/outcomes') reads += 1
    return node.handle(request)
  })
  renderApp({ path: '/org/acme/app?tab=goal', node, client, enrolled: true })
  await card('Activation')
  await waitFor(() => expect(reads).toBeGreaterThan(0))
  await new Promise((resolve) => setTimeout(resolve, 300))
  const settled = reads
  try {
    for (let comeBack = 0; comeBack < 3; comeBack += 1) {
      await act(async () => {
        focusManager.setFocused(false)
        focusManager.setFocused(true)
      })
    }
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(reads, 'a refusal is the same at every read, so coming back to the window does not ask for it again').toBe(settled)
  } finally {
    focusManager.setFocused(undefined)
  }
})

it('shows the nearest target above as a reference, and does not give it to the unit', async () => {
  open('app')
  const activation = await card('Activation')
  expect(activation.getByText('Upper unit (Product): target 50%, by Jun 30, 2027')).toBeInTheDocument()
  // A KPI that only an upper unit has a target for is listed, with no target of the unit's own.
  const leadTime = await card('Lead time of a feature')
  expect(leadTime.getByText('This unit has no target for this KPI.')).toBeInTheDocument()
  expect(leadTime.getByText('Upper unit (Development): target 2d, by Mar 31, 2027')).toBeInTheDocument()
  expect(leadTime.queryByText(/^Target /)).not.toBeInTheDocument()
  expect(screen.getByText('A target of an upper unit is shown as a reference. A unit does not inherit it.')).toBeInTheDocument()
})

it('shows the top unit its own targets only: it has no unit above to refer to', async () => {
  open('product')
  const revenue = await card('Monthly revenue')
  expect(revenue.getByText(/^Target ¥5,000,000, by Jun 30, 2027$/)).toBeInTheDocument()
  expect(revenue.queryByText(/Upper unit/)).not.toBeInTheDocument()
  expect(screen.queryByText('A target of an upper unit is shown as a reference. A unit does not inherit it.')).not.toBeInTheDocument()
})

it('draws the course of a KPI’s numbers beside its target for the owner, and a gap is not a number', async () => {
  open('app', { outcomes: true })
  const activation = await card('Activation')
  expect(await activation.findByRole('img', { name: 'Nov 24: 43.2%' })).toBeInTheDocument()
  expect(activation.queryByText(/^Last number entered: /)).toBeNull()
  expect(activation.getByText('Whole org'), 'the number says whose it is where it is drawn').toBeInTheDocument()
  // The numbers are the whole org's: a unit's target is never set beside them as if they were the unit's.
  expect(screen.getByText('These numbers are for the whole org. Numbers for individual units are not available yet.')).toBeInTheDocument()
  const leadTime = await card('Lead time of a feature')
  expect(await leadTime.findByText('No number has been entered yet.')).toBeInTheDocument()
})

it('draws the target across the course on the org’s top unit, whose numbers these are', async () => {
  open('product', { outcomes: true })
  const activation = await card('Activation')
  expect(await activation.findByText('Target 50%')).toBeInTheDocument()
  expect((await card('Monthly revenue')).getByText('Target ¥5,000,000')).toBeInTheDocument()
})

it('shows progress from the first recorded day instead of repeating the target and direction', async () => {
  open('product', { outcomes: true })
  const activation = await card('Activation')
  expect(await activation.findByRole('img', { name: '20% of the way to the target' })).toBeInTheDocument()
  expect(activation.getByText('43.2%').parentElement).toHaveTextContent('43.2%50%')
  expect(activation.getByRole('img', { name: 'Nov 24: 43.2%' })).toHaveAttribute('tabindex', '0')
  expect(activation.queryByText(/^Last number entered: /)).toBeNull()
  expect(activation.getByText('By Jun 30, 2027')).toBeInTheDocument()
  expect(activation.getByText('Better')).toBeInTheDocument()
  expect(activation.getByText('Since Nov 17')).toBeInTheDocument()
  expect(activation.queryByText('Higher is better.')).toBeNull()
  expect(activation.queryByText('Target 50%, by Jun 30, 2027')).toBeNull()
  const revenue = await card('Monthly revenue')
  expect(revenue.getByText('Since Oct 31')).toBeInTheDocument()
})

it('does not set the target of a unit further down across the numbers of the whole org', async () => {
  open('app', { outcomes: true })
  const activation = await card('Activation')
  expect(await activation.findByRole('group', { name: 'Activation, over the period' })).toBeInTheDocument()
  expect(activation.queryByText(/^Target 41\.5%$/)).not.toBeInTheDocument()
  expect(document.querySelector('.kpi-trend-target')).toBeNull()
})

it.each([
  [{ unread: true }, 'Plugin: Cannot be read'],
  [{ uncounted: 'nothingToCount' }, 'Plugin: Nothing to count'],
  [{ uncounted: 'countedElsewhere' }, 'Plugin: Counted on another node'],
  [{ uncounted: 'noTeamOrRepository' }, 'Plugin: Its unit has no team or repository to count'],
  [{ uncounted: 'sharedRepository' }, 'Plugin: Not counted, the repository is shared'],
])('says on a goal’s KPI what its plugin says of its number, with a number and without one: %o', async (marks, words) => {
  const node = createTestNode({ chart: 'goals', now: NOW, outcomes: true })
  const marked = createApiClient(async (request) => {
    const response = await node.handle(request)
    if (!new URL(request.url, 'http://mock.local').pathname.endsWith('/outcomes')) return response
    const body = (await response.json()) as { series: object[] }
    return new Response(JSON.stringify({ ...body, series: body.series.map((one) => ({ ...one, ...marks })) }), { headers: response.headers })
  })
  renderApp({ path: '/org/acme/app?tab=goal', locale: 'en', node, client: marked, enrolled: true })
  expect(await (await card('Activation')).findByText(words)).toBeInTheDocument()
  expect(await (await card('Lead time of a feature')).findByText(words)).toBeInTheDocument()
})

it('does not say anything about the numbers to a reader who is not the owner, and still shows the targets', async () => {
  open('app')
  const activation = await card('Activation')
  expect(activation.getByText('Target 41.5%, by Mar 31, 2027')).toBeInTheDocument()
  await screen.findByText('A target of an upper unit is shown as a reference. A unit does not inherit it.', undefined, { timeout: 5000 })
  expect(screen.queryByText(/could not be read|Last number entered|No number has been entered|whole org/)).not.toBeInTheDocument()
})

it('draws a bar for the numbers while they are read, beside the targets', async () => {
  const node = createTestNode({ chart: 'goals', now: NOW, outcomes: true })
  const chart = await node.handle(new Request('http://mock.local/api/orgs/acme/chart')).then((answer) => answer.json())
  const api = createApiClient((request) => (new URL(request.url, 'http://mock.local').pathname.endsWith('/outcomes') ? new Promise<Response>(() => undefined) : node.handle(request)))
  const queries = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  render(
    <I18nProvider initial="en">
      <ApiProvider client={api}>
        <QueryClientProvider client={queries}>
          <GoalTab org="acme" chart={chart} unit="app" />
        </QueryClientProvider>
      </ApiProvider>
    </I18nProvider>,
  )
  const activation = await card('Activation')
  expect(activation.getByText('Target 41.5%, by Mar 31, 2027')).toBeInTheDocument()
  expect(document.querySelector('.unit-goal-course[aria-busy="true"]')).not.toBeNull()
  expect(screen.queryByText('The numbers of the KPIs could not be read.')).not.toBeInTheDocument()
})

it('says the numbers could not be read when the node failed, and keeps the targets', async () => {
  open('app', { outcomes: true, outcomesFailWith: 503 })
  expect(await screen.findByText('The numbers of the KPIs could not be read.', undefined, { timeout: 5000 })).toBeInTheDocument()
  const activation = await card('Activation')
  expect(activation.getByText('Target 41.5%, by Mar 31, 2027')).toBeInTheDocument()
})

it('says a unit has no targets when the org has stated none', async () => {
  open('studio', { chart: 'sample' })
  expect(await screen.findByRole('heading', { name: 'This unit has no targets yet' }, { timeout: 5000 })).toBeInTheDocument()
  expect(screen.queryByRole('article')).not.toBeInTheDocument()
})

it('says the same in Japanese, with the year of the deadline and the upper unit’s name', async () => {
  open('app', { outcomes: true }, 'ja')
  const activation = await card('Activation')
  expect(await activation.findByText('組織全体'), 'the number says whose it is').toBeInTheDocument()
  expect(activation.getByText('目標 41.5%（2027年3月31日まで）')).toBeInTheDocument()
  expect(activation.getByText('上のチーム（Product）の目標: 50%（2027年6月30日まで）')).toBeInTheDocument()
})

describe('the readings', () => {
  const readings = async () => within(await screen.findByRole('region', { name: 'Readings' }, { timeout: 5000 }))

  it('list the aims of the unit’s team for the owner, under the team’s name, with each state the old results page says', async () => {
    open('app', { outcomes: true })
    const shown = await readings()
    expect(await shown.findByRole('heading', { name: 'App team' })).toBeInTheDocument()
    expect(shown.getAllByRole('listitem')).toHaveLength(8)
    expect(document.querySelector('.unit-goal-readings [aria-busy="true"]')).toBeNull()
    expect(shown.getByText('Not shipped yet: nothing to compare.')).toBeInTheDocument()
    expect(shown.getAllByText('The figure moved after the work shipped. That does not say the work moved it.')).toHaveLength(2)
    expect(shown.getAllByText(/^Aim: Activation/).length).toBeGreaterThan(0)
    expect(shown.queryByText(/^Aim: activation/)).not.toBeInTheDocument()
  })

  it('stay fresh for two polls once read, so a tab that comes back does not ask again at once', async () => {
    open('app', { outcomes: true })
    await (await readings()).findByRole('heading', { name: 'App team' })
    expect(currentQueryClient().getQueryCache().find({ queryKey: ['readings', 'acme'] })?.isStale()).toBe(false)
  })

  it('take in the teams of the units under the unit, and none of the units beside it', async () => {
    open('dev', { outcomes: true })
    expect(await (await readings()).findAllByRole('listitem')).toHaveLength(8)
    expect(screen.queryByText('No team of this unit has an aim yet, so there is nothing to read.')).not.toBeInTheDocument()
  })

  it('say that no team of the unit has an aim, where none does', async () => {
    open('labs', { outcomes: true })
    const shown = await readings()
    expect(await shown.findByText('No team of this unit has an aim yet, so there is nothing to read.')).toBeInTheDocument()
    expect(shown.queryByRole('listitem')).not.toBeInTheDocument()
  })

  it('are not drawn nor explained for a viewer the node refuses them to', async () => {
    open('app')
    await card('Activation')
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(screen.queryByRole('region', { name: 'Readings' })).not.toBeInTheDocument()
    expect(screen.queryByText('The readings could not be read.')).not.toBeInTheDocument()
  })

  it('draw their heading and lead while the node has not answered, with a bar where the teams go and no team yet', async () => {
    const node = createTestNode({ chart: 'goals', now: NOW, outcomes: true })
    const client = createApiClient((request) => (new URL(request.url).pathname.endsWith('/outcomes/readings') ? new Promise<Response>(() => undefined) : node.handle(request)))
    renderApp({ path: '/org/acme/app?tab=goal', node, client, enrolled: true })
    const shown = await readings()
    expect(shown.getByText(/^For each aim of a team’s plan/)).toBeInTheDocument()
    expect(shown.getByRole('heading', { level: 3, name: 'Readings' })).toBeInTheDocument()
    expect(document.querySelector('.unit-goal-readings [aria-busy="true"] .skeleton')).not.toBeNull()
    expect(shown.queryByRole('heading', { name: 'App team' })).not.toBeInTheDocument()
    expect(shown.queryByRole('listitem')).not.toBeInTheDocument()
    expect(shown.queryByText('No team of this unit has an aim yet, so there is nothing to read.')).not.toBeInTheDocument()
  })

  it('are not drawn, not even their heading, for a viewer refused the numbers while the readings have not answered', async () => {
    const node = createTestNode({ chart: 'goals', now: NOW })
    const client = createApiClient((request) => (new URL(request.url).pathname.endsWith('/outcomes/readings') ? new Promise<Response>(() => undefined) : node.handle(request)))
    renderApp({ path: '/org/acme/app?tab=goal', node, client, enrolled: true })
    await card('Activation')
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(screen.queryByRole('region', { name: 'Readings' })).not.toBeInTheDocument()
  })

  it.each([403, 404])('are left out, heading and all, when the node answers the readings with %s', async (status) => {
    const node = createTestNode({ chart: 'goals', now: NOW, outcomes: true })
    const client = createApiClient((request) => (new URL(request.url).pathname.endsWith('/outcomes/readings') ? Promise.resolve(Response.json({ error: 'not yours' }, { status })) : node.handle(request)))
    renderApp({ path: '/org/acme/app?tab=goal', node, client, enrolled: true })
    await card('Activation')
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Readings' })).not.toBeInTheDocument())
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(screen.queryByRole('region', { name: 'Readings' })).not.toBeInTheDocument()
    expect(screen.queryByText('The readings could not be read.')).not.toBeInTheDocument()
  })

  it('say that they could not be read when the node fails, and no aim is called missing', async () => {
    const node = createTestNode({ chart: 'goals', now: NOW, outcomes: true })
    const client = createApiClient((request) => (new URL(request.url).pathname.endsWith('/outcomes/readings') ? Promise.resolve(Response.json({ error: 'broken' }, { status: 500 })) : node.handle(request)))
    renderApp({ path: '/org/acme/app?tab=goal', node, client, enrolled: true })
    expect(await screen.findByText('The readings could not be read.', undefined, { timeout: 5000 })).toBeInTheDocument()
    expect(screen.queryByText('No team of this unit has an aim yet, so there is nothing to read.')).not.toBeInTheDocument()
  })

  it('say that no team has an aim in the owner’s Japanese', async () => {
    open('labs', { outcomes: true }, 'ja')
    expect(await screen.findByText('このチームのエージェントのチームには、まだどこにも狙いがないため、読み取る対象がありません。', undefined, { timeout: 5000 })).toBeInTheDocument()
  })
})

it('does not ask a viewer the node refuses the readings to again when the window, the connection or the tab comes back', async () => {
  // The tickets give the unit a tab to leave to.
  const node = createTestNode({ chart: 'goals', now: NOW, outcomes: true, tickets: true })
  let reads = 0
  const client = createApiClient((request) => {
    if (new URL(request.url).pathname !== '/api/orgs/acme/outcomes/readings') return node.handle(request)
    reads += 1
    return Promise.resolve(Response.json({ error: 'not yours' }, { status: 403 }))
  })
  renderApp({ path: '/org/acme/app?tab=goal', node, client, enrolled: true })
  await card('Activation')
  await waitFor(() => expect(reads).toBeGreaterThan(0))
  await new Promise((resolve) => setTimeout(resolve, 300))
  const settled = reads
  try {
    for (let comeBack = 0; comeBack < 3; comeBack += 1) {
      await act(async () => {
        focusManager.setFocused(false)
        focusManager.setFocused(true)
      })
    }
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(reads, 'a refusal of the readings is the same at every read').toBe(settled)
    for (let comeBack = 0; comeBack < 3; comeBack += 1) {
      await act(async () => {
        onlineManager.setOnline(false)
        onlineManager.setOnline(true)
      })
    }
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(reads, 'nor when the connection comes back').toBe(settled)
    const user = userEvent.setup()
    await user.click(screen.getByRole('link', { name: 'Tasks' }))
    await waitFor(() => expect(document.querySelector('.unit-goal')).toBeNull())
    await user.click(screen.getByRole('link', { name: 'Targets' }))
    await card('Activation')
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(reads, 'nor when the tab comes back').toBe(settled)
  } finally {
    focusManager.setFocused(undefined)
    onlineManager.setOnline(true)
  }
})
