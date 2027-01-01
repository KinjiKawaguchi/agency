import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createMemoryHistory, createRootRoute, createRoute, createRouter, RouterProvider } from '@tanstack/react-router'
import { act, cleanup, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { I18nProvider } from '@/i18n'
import { budgetChart, budgetFunding, sameFunding, teamBudget } from '@/test/unitBudget'
import type { UnitBudgets } from '@/api/clientApi'
import type { BudgetFunding } from './fundingAnswers'
import { POLL_MS } from '@/api/queries'
import BudgetTab from './BudgetTab'
import { partInfo } from '@/shared/partInfo'

// What is behind the ⓘ is read here, and its file comes later than the page.
beforeAll(() => partInfo.load())

const moduleLoad = vi.hoisted(() => ({ failFirst: false, attempts: 0 }))
vi.mock('./parts', async (original) => {
  const { subscriptions } = await original<typeof import('./parts')>()
  return { subscriptions: {
    now: () => moduleLoad.failFirst && moduleLoad.attempts < 2 ? undefined : subscriptions.now(),
    load: () => {
      if (!moduleLoad.failFirst) return subscriptions.load()
      moduleLoad.attempts += 1
      return moduleLoad.attempts === 1 ? Promise.reject(new TypeError('module unavailable')) : subscriptions.load()
    },
  } }
})

// The fixture's funding windows reset at fixed times (src/test/unitBudget.ts): the clock stands inside the week they belong to, so that what a window says (how far it is,
// whether it runs out before it resets) is the same whatever day the test runs. A test that needs another time sets its own.
beforeEach(() => vi.useFakeTimers({ toFake: ['Date'], now: new Date('2026-12-02T12:00:00Z') }))
afterEach(() => {
  vi.useRealTimers()
  moduleLoad.failFirst = false
  moduleLoad.attempts = 0
})

function show(options: { allocation?: UnitBudgets; allocationStatus?: number; partial?: boolean; zero?: boolean; fundingStatus?: number; accessStatus?: number; fundingOutcome?: () => number | undefined; budgetStatus?: number; deniedChild?: boolean; differentWeek?: boolean; locale?: 'en' | 'ja'; capabilities?: string[]; funding?: BudgetFunding | (() => BudgetFunding); wait?: Promise<void>; fail?: () => boolean; ownTeam?: 'failed' | 'partial' | 'waits' | 'zero' } = {}) {
  const calls: string[] = []
  const api = createApiClient(async request => {
    const path = new URL(request.url).pathname
    calls.push(path)
    if (path === '/api/about') return Response.json({ capabilities: options.capabilities ?? ['budget', 'orgProgress'] })
    if (path === '/api/orgs/acme/budget') return options.allocationStatus === undefined ? Response.json(options.allocation) : Response.json({ error: 'fixture allocation failure' }, { status: options.allocationStatus })
    if (path.endsWith('/budget')) {
      if (options.budgetStatus !== undefined && (!options.deniedChild || path.includes('/lab/'))) return Response.json({ error: 'fixture budget refusal' }, { status: options.budgetStatus })
      await options.wait
      if (options.fail?.()) return Response.json({ error: 'fixture unavailable' }, { status: 503 })
      const own = path.includes('/design/') ? options.ownTeam : undefined
      if (own === 'waits') await new Promise(() => undefined)
      if (own === 'failed') return Response.json({ error: 'fixture unavailable' }, { status: 503 })
      const amount = path.includes('/design/') ? 10 : path.includes('/product/') ? 30 : 60
      const isPartial = own === 'partial' || (options.partial === true && path.includes('/lab/'))
      return Response.json(teamBudget(options.zero || own === 'zero' ? 0 : amount, isPartial, options.differentWeek === true && path.includes('/lab/') ? '2026-12-07' : '2026-11-30'))
    }
    const funding = typeof options.funding === 'function' ? options.funding() : options.funding ?? budgetFunding
    if (path === '/api/funding') return options.accessStatus === undefined ? Response.json(funding.funding) : Response.json({ error: 'fixture access refusal' }, { status: options.accessStatus })
    if (path.endsWith('/progress')) {
      const status = options.fundingOutcome?.() ?? options.fundingStatus
      return status !== undefined ? Response.json({ error: 'fixture funding failure' }, { status }) : Response.json(funding)
    }
    throw new Error(`Unexpected fixture call: ${path}`)
  })
  const root = createRootRoute()
  const route = createRoute({ getParentRoute: () => root, path: '/org/{-$org}/{-$unit}', component: () => <BudgetTab org="acme" chart={budgetChart} unit="design" /> })
  const history = createMemoryHistory({ initialEntries: ['/org/acme'] })
  const router = createRouter({ routeTree: root.addChildren([route]), history })
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  render(<I18nProvider initial={options.locale ?? 'ja'}><ApiProvider client={api}><QueryClientProvider client={client}><RouterProvider router={router} /></QueryClientProvider></ApiProvider></I18nProvider>)
  return { calls, client }
}

describe('the budget tab', () => {
  it('retries the subscription module after it could not load', async () => {
    moduleLoad.failFirst = true
    const { calls } = show({ locale: 'en' })
    const retry = await screen.findByRole('button', { name: 'Load again' }, { timeout: 5000 })
    expect(moduleLoad.attempts).toBe(1)
    expect(await screen.findByText('$100')).toBeInTheDocument()
    await userEvent.click(retry)
    expect(await screen.findByRole('heading', { name: '制作チームの契約' }, { timeout: 5000 })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Load again' })).not.toBeInTheDocument()
    expect(moduleLoad.attempts).toBe(2)
    expect(calls).toContain('/api/orgs/acme/progress')
  })

  it('draws the node’s week, subtree totals, exact mock words and only the home threshold', async () => {
    const { calls } = show()
    expect(await screen.findByText('$100')).toBeInTheDocument()
    expect(screen.getByText('予算は未設定です')).toBeInTheDocument()
    const since = await screen.findByText(/11月30日 から/)
    expect(since.closest('[popover]')).toHaveAttribute('aria-label', '「週次予算」について')
    expect(screen.getByRole('button', { name: '「週次予算」について' })).toBeInTheDocument()
    expect(screen.getByText('使った金額の内訳')).toBeInTheDocument()
    expect(screen.getByRole('link', { name: '調査' })).toHaveAttribute('href', '/org/acme/research?tab=budget')
    const home = (await screen.findByRole('heading', { name: '制作チームの契約' })).closest('.sub-card') as HTMLElement
    const remote = screen.getByRole('heading', { name: '調査チームの契約' }).closest('.sub-card') as HTMLElement
    expect(within(home).getByRole('meter', { name: '枠の 86% を使用、しきい値は 80%' })).toBeInTheDocument()
    expect(within(home).getByText('80% を超えています')).toBeInTheDocument()
    expect(within(remote).getByRole('meter', { name: '枠の 91% を使用' })).toBeInTheDocument()
    expect(within(remote).queryByText(/しきい値/)).toBeNull()
    expect(calls.filter(path => path.endsWith('/budget'))).toHaveLength(3)
    expect(calls.some(path => path.includes('elsewhere'))).toBe(false)
    expect(screen.queryByRole('button', { name: /予算を決める|編集/ })).toBeNull()
  })
  it('shows an unread team and a partial amount, never its reported placeholder zero', async () => {
    show({ partial: true })
    expect(await screen.findByText('$40')).toBeInTheDocument()
    expect(screen.getByText('海外の調査の使った金額は、ここでは読めません。')).toBeInTheDocument()
    expect(screen.getByText('読めた金額だけを表示しています。')).toBeInTheDocument()
    expect(screen.getByText('使った金額は、まだ分かりません。')).toBeInTheDocument()
  })
  it('keeps fixed words while loading values and does not show subscriptions for real zero', async () => {
    let release!: () => void
    const wait = new Promise<void>(resolve => { release = resolve })
    show({ wait, zero: true })
    expect(await screen.findByRole('heading', { name: '週次予算' })).toBeInTheDocument()
    expect(screen.queryByText('$0')).toBeNull()
    release()
    await waitFor(() => expect(document.querySelector('.budget-number')).toHaveTextContent('$0'))
    expect(screen.queryByRole('heading', { name: '契約' })).toBeNull()
  })
  it('keeps spend and offers retry when funding is temporarily unavailable', async () => {
    show({ fundingStatus: 503 })
    expect(await screen.findByText('$100')).toBeInTheDocument()
    expect(await screen.findByRole('alert')).toHaveTextContent('ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。')
    expect(screen.getByText('$100')).toBeInTheDocument()
  })
  it('draws a node whose subscriptions could not be reached with a retry that reads them again, and the node’s reason nowhere', async () => {
    const user = userEvent.setup()
    let isReachable = false
    const homeAndLab = (): BudgetFunding => isReachable ? budgetFunding : {
      ...budgetFunding,
      funding: { nodes: budgetFunding.funding.nodes.map(node => node.isHome ? node : { node: node.node, isHome: false, state: 'unreachable' as const, reason: 'private node diagnostic' }) },
    }
    const { calls } = show({ locale: 'en', funding: homeAndLab })
    expect(await screen.findByText('Could not be read.')).toBeInTheDocument()
    expect(screen.getByText('Not readable')).toBeInTheDocument()
    expect(screen.getByText('制作チームの契約')).toBeInTheDocument()
    expect(screen.queryByText('調査チームの契約')).toBeNull()
    expect(document.body).not.toHaveTextContent('private node diagnostic')
    const reads = (): number => calls.filter(path => path.endsWith('/progress')).length
    const before = reads()
    isReachable = true
    await user.click(screen.getByRole('button', { name: 'Read again' }))
    expect(await screen.findByText('調査チームの契約')).toBeInTheDocument()
    expect(reads()).toBeGreaterThan(before)
    expect(screen.queryByText('Could not be read.')).toBeNull()
    expect(screen.queryByRole('button', { name: 'Read again' })).toBeNull()
  })
  it.each([['notShown', 'Not shared', 'This node is set not to show its usage.'], ['notOffered', 'Not supported', '0.9.0 cannot share its subscriptions.']] as const)('draws a node that is %s with its reason and no retry: asking again would say the same', async (state, tag, reason) => {
    show({ locale: 'en', funding: () => ({
      ...budgetFunding,
      funding: { nodes: budgetFunding.funding.nodes.map(node => node.isHome ? node : state === 'notShown' ? { node: node.node, isHome: false, state } : { node: node.node, isHome: false, state, release: '0.9.0' }) },
    }) })
    expect(await screen.findByText('制作チームの契約')).toBeInTheDocument()
    expect(screen.getByText(tag)).toBeInTheDocument()
    expect(screen.getByText(reason)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Read again' })).toBeNull()
  })
  it('groups the sources by node: the home node first, with its tag, and another node with what is read of it', async () => {
    show({ locale: 'en' })
    expect(await screen.findByText('This node')).toBeInTheDocument()
    expect(screen.getByText('Home')).toBeInTheDocument()
    expect(screen.getByText('調査ノード')).toBeInTheDocument()
    expect(screen.getByText('Readable (usage and reset only)')).toBeInTheDocument()
  })
  it('draws both windows and keeps the threshold weekly and the reset countdown local', async () => {
    // The fixture's windows reset on fixed days: the clock stands before both, so that the resets are still to come however late the test runs.
    vi.useFakeTimers({ toFake: ['Date'], now: new Date('2026-12-05T12:00:00Z') })
    const funding: BudgetFunding = { ...budgetFunding, funding: { nodes: budgetFunding.funding.nodes.map((node) =>
      node.state !== 'read' || !node.isHome ? node : { ...node, sources: node.sources.map((plan) => ({
        ...plan, windows: [...plan.windows, { name: 'fiveHour', lengthHours: 5, utilization: 74, resetsAt: '2026-12-05T17:00:00Z' }],
      })) },
    ) } }
    show({ locale: 'en', funding })
    const home = (await screen.findByRole('heading', { name: '制作チームの契約' })).closest('.sub-card') as HTMLElement
    const remote = screen.getByRole('heading', { name: '調査チームの契約' }).closest('.sub-card') as HTMLElement
    expect(within(home).getAllByText(/Resets .* \(.* left\)/)).toHaveLength(2)
    expect(remote.querySelector('.sub-reset')).toHaveAttribute('title', expect.stringMatching(/^Resets /))
    expect(within(remote).queryByText(/left\)/)).toBeNull()
    expect(within(home).getAllByRole('meter')).toHaveLength(2)
    expect(within(home).getByRole('meter', { name: '74% of the allowance used' })).toBeInTheDocument()
    expect(within(home).getByRole('meter', { name: '86% of the allowance used, threshold 80%' })).toBeInTheDocument()
  })

  it('folds later plans behind a button and keeps the warning on a later plan visible', async () => {
    const funding: BudgetFunding = { ...budgetFunding, funding: { nodes: budgetFunding.funding.nodes.map((node) =>
      node.state !== 'read' || !node.isHome ? node : { ...node, sources: Array.from({ length: 8 }, (_, index) => ({
        id: index === 7 ? 'plan' : `plan-${index}`, label: `Plan ${index + 1}`, kind: 'subscription', sameAs: [],
        windows: [{ name: 'sevenDay', lengthHours: 168, utilization: index === 7 ? 86 : 35, resetsAt: '2026-12-07T00:00:00Z' }],
      })) },
    ) } }
    show({ locale: 'en', funding })
    expect(await screen.findByText('Over 80%')).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'Plan 8' })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Plan 7' })).toBeNull()
    await userEvent.click(screen.getByRole('button', { name: '2 more' }))
    expect(screen.getByRole('heading', { name: 'Plan 7' })).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Fold subscriptions' }))
    expect(screen.queryByRole('heading', { name: 'Plan 7' })).toBeNull()
  })
  it('offers a real retry after every budget read fails', async () => {
    let fail = true
    const user = userEvent.setup()
    show({ fail: () => fail })
    expect(await screen.findByRole('alert')).toHaveTextContent('ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。')
    expect(screen.queryByText('$0')).toBeNull()
    fail = false
    await user.click(screen.getByRole('button', { name: 'もう一度試す' }))
    expect(await screen.findByText('$100')).toBeInTheDocument()
  })
  it('does not call a route the node has not offered', async () => {
    const { calls } = show({ capabilities: [] })
    expect(await screen.findByText('このノードは、予算や契約の読み取りに対応していません。')).toBeInTheDocument()
    expect(calls).toEqual(['/api/about'])
  })
  it.each([403, 404])('silently hides forbidden funding and does not poll it after %i', async fundingStatus => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    try {
      const { calls, client } = show({ fundingStatus })
      await waitFor(() => expect(client.getQueryData(['unit-budget-funding', 'acme'])).toEqual({ status: 'none' }))
      expect(await screen.findByText('$100')).toBeInTheDocument()
      await waitFor(() => expect(screen.queryByRole('heading', { name: '契約' })).toBeNull())
      expect(screen.queryByRole('alert')).toBeNull()
      await act(async () => { await vi.advanceTimersByTimeAsync(POLL_MS * 3) })
      expect(calls.filter(path => path.endsWith('/progress'))).toHaveLength(1)
      expect(await screen.findByText('$100')).toBeInTheDocument()
      client.clear()
    } finally { vi.useRealTimers() }
  })
  it.each([
    ['ja', '海外の調査は、ほかと別の週の金額を返したため、合計には足していません。'],
    ['en', '海外の調査 answered for a different week, so their amounts are not added to the total.'],
  ] as const)('names a different week without claiming that its answer was not read (%s)', async (locale, notice) => {
    show({ differentWeek: true, locale })
    expect(await screen.findByText(notice)).toBeInTheDocument()
    expect(screen.queryByText(/ここでは読めません|could not be read here/)).toBeNull()
    expect(screen.queryByText('$0')).toBeNull()
    expect(document.querySelector('.budget-number')).toBeNull()
    expect(document.querySelector('.budget-row')).toBeNull()
  })

  it.each([403, 404])('silently hides denied team budgets and stops polling after %i', async budgetStatus => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    try {
      const { calls, client } = show({ budgetStatus, deniedChild: true })
      await waitFor(() => expect(client.getQueryData(['unit-budget', 'acme', budgetChart.version, 'design'])).toEqual({ status: 'none' }))
      await act(async () => { await vi.advanceTimersByTimeAsync(500) })
      await waitFor(() => expect(screen.queryByRole('heading', { name: '週次予算' })).toBeNull())
      expect(screen.queryByRole('alert')).toBeNull()
      await act(async () => { await vi.advanceTimersByTimeAsync(POLL_MS * 3) })
      expect(calls.filter(path => path.endsWith('/budget'))).toHaveLength(3)
      expect(await screen.findByRole('heading', { name: '制作チームの契約' })).toBeInTheDocument()
      expect(screen.queryByText('$0')).toBeNull()
      client.clear()
    } finally { vi.useRealTimers() }
  })

  it('keeps the tab reachable when its access probe has an outage', async () => {
    show({ accessStatus: 503 })
    expect(await screen.findByText('$100')).toBeInTheDocument()
    expect(await screen.findByRole('heading', { name: '制作チームの契約' })).toBeInTheDocument()
  })
  it.each([403, 404])('shows org-reader spend and breakdown after funding access %i without a complaint or funding polls', async accessStatus => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    try {
      const { calls, client } = show({ accessStatus })
      await waitFor(() => expect(client.getQueryData(['unit-budget-access'])).toBe('none'))
      expect(await screen.findByText('$100')).toBeInTheDocument()
      expect(screen.getByRole('heading', { name: '使った金額の内訳' })).toBeInTheDocument()
      expect(screen.queryByRole('heading', { name: '契約' })).toBeNull()
      await act(async () => { await vi.advanceTimersByTimeAsync(POLL_MS * 3) })
      expect(screen.queryByRole('alert')).toBeNull()
      expect(calls.filter(path => path === '/api/funding')).toHaveLength(1)
      expect(calls.some(path => path.endsWith('/budget'))).toBe(true)
      expect(calls.some(path => path.endsWith('/progress'))).toBe(false)
      client.clear()
    } finally { vi.useRealTimers() }
  })
  it.each([403, 404])('removes prior funding after access changes to %i and stops further polls', async status => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    try {
      let denied = false
      const { calls, client } = show({ fundingOutcome: () => denied ? status : undefined })
      expect(await screen.findByRole('heading', { name: '制作チームの契約' })).toBeInTheDocument()
      denied = true
      await act(async () => { await client.refetchQueries({ queryKey: ['unit-budget-funding', 'acme'] }) })
      await waitFor(() => expect(screen.queryByRole('heading', { name: '契約' })).toBeNull())
      expect(screen.queryByRole('alert')).toBeNull()
      await act(async () => { await vi.advanceTimersByTimeAsync(POLL_MS * 3) })
      expect(calls.filter(path => path.endsWith('/progress'))).toHaveLength(2)
      client.clear()
    } finally { vi.useRealTimers() }
  })

  it.each([403, 404])('shows nothing to an answerer when both parts return %i', async status => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    try {
      const { calls, client } = show({ budgetStatus: status, accessStatus: status })
      await waitFor(() => expect(client.getQueryData(['unit-budget', 'acme', budgetChart.version, 'design'])).toEqual({ status: 'none' }))
      await waitFor(() => expect(document.querySelector('.unit-budget')).toBeEmptyDOMElement())
      await act(async () => { await vi.advanceTimersByTimeAsync(POLL_MS * 3) })
      expect(screen.queryByRole('alert')).toBeNull()
      expect(calls.filter(path => path.endsWith('/budget'))).toHaveLength(3)
      expect(calls.filter(path => path === '/api/funding')).toHaveLength(1)
      expect(calls.some(path => path.endsWith('/progress'))).toBe(false)
      client.clear()
    } finally { vi.useRealTimers() }
  })

  it('keeps readable subscriptions when spend fails, and retries just the failed read', async () => {
    let fail = true
    const user = userEvent.setup()
    const { calls } = show({ fail: () => fail })
    expect(await screen.findByRole('alert')).toHaveTextContent('ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。')
    expect(await screen.findByRole('heading', { name: '制作チームの契約' })).toBeInTheDocument()
    expect(document.querySelector('.budget-number')).toBeNull()
    fail = false
    await user.click(screen.getByRole('button', { name: 'もう一度試す' }))
    expect(await screen.findByText('$100')).toBeInTheDocument()
    expect(calls.filter(path => path.endsWith('/progress'))).toHaveLength(1)
  })

})

const allocations: UnitBudgets = {
  org: 'acme', weekStart: '2026-11-30', generatedAt: '2026-12-01T00:00:00Z', total: { spentUsd: 100 },
  units: [{ unit: 'design', capUsd: 200, spentUsd: 100, state: 'ok', givenUsd: 150 },
    { unit: 'product', capUsd: 150, spentUsd: 30, state: 'ok' }, { unit: 'research', spentUsd: 60 }],
}
it.each([
  ['ja', '制作チームの契約', '調査チームの契約', '調査ノード の 調査チームの契約 と同じ', 'このノード の 制作チームの契約 と同じ', 'https://far.example.test の max と同じ'],
  ['en', '制作チームの契約', '調査チームの契約', 'Same as 調査チームの契約 on 調査ノード', 'Same as 制作チームの契約 on このノード', 'Same as max on https://far.example.test'],
] as const)('says on both cards that two subscriptions report the same one, as the node says (%s)', async (locale, home, remote, homeSays, remoteSays, unread) => {
  show({ funding: sameFunding, locale })
  const homeCard = (await screen.findByRole('heading', { name: home })).closest('.sub-card') as HTMLElement
  const remoteCard = screen.getByRole('heading', { name: remote }).closest('.sub-card') as HTMLElement
  expect(within(homeCard).getByText(homeSays)).toBeInTheDocument()
  expect(within(homeCard).getByText(unread)).toBeInTheDocument()
  expect(within(remoteCard).getByText(remoteSays)).toBeInTheDocument()
  expect(within(remoteCard).queryByText(homeSays)).toBeNull()
  expect(screen.queryByRole('heading', { name: '調査チームのAPIキー' })).toBeNull()
})
it('says nothing of the same subscription when the node names none', async () => {
  show()
  await screen.findByRole('heading', { name: '制作チームの契約' })
  expect(screen.queryByText(/と同じ$/)).toBeNull()
})
const withDesign = (design: Partial<UnitBudgets['units'][number]>): UnitBudgets => ({ ...allocations, units: allocations.units.map(one => one.unit === 'design' ? { ...one, ...design } : one) })
it.each([
  ['within its budget', withDesign({}), '$200'],
  ['over its budget', withDesign({ spentUsd: 250, state: 'over' }), '$200'],
  ['having given more than its budget', withDesign({ capUsd: 100, givenUsd: 150, exceeded: true }), '$100'],
] as const)('says the budget once with spend above its bar, for a unit %s (%s)', async (_state, allocation, amount) => {
  for (const locale of ['ja', 'en'] as const) {
    cleanup()
    show({ allocation, capabilities: ['budget', 'unitBudgets', 'orgProgress'], locale })
    await screen.findByRole('heading', { name: '制作チームの契約' })
    const weekly = screen.getByRole('region', { name: locale === 'ja' ? '週次予算' : 'Weekly budget' })
    const spent = allocation.units.find(row => row.unit === 'design')!.spentUsd
    const label = locale === 'ja' ? `予算 ${amount} に対して $${spent} を使用` : `$${spent} spent against a budget of ${amount}`
    expect(within(weekly).getByRole('meter', { name: label })).toHaveAttribute('aria-valuenow', String(spent))
    expect(within(weekly).getAllByText(`/ ${amount}`)).toHaveLength(1)
    expect(weekly.querySelector('.gauge-limit-label, .limit')).toBeNull()
    expect(weekly.querySelector('.gauge-box')).toHaveTextContent(/^$/)
  }
})
it('orders weekly spend, the one breakdown and subscriptions, with the unit’s own line from its team', async () => {
  show({ allocation: allocations, capabilities: ['budget', 'unitBudgets', 'orgProgress'] })
  await screen.findByRole('heading', { name: '制作チームの契約' })
  expect(screen.getAllByRole('heading', { level: 3 }).map(one => one.textContent)).toEqual(['週次予算', '内訳', '契約', '制作チームの契約', '調査チームの契約'])
  expect(await screen.findByText('デザインに直接所属')).toBeInTheDocument()
  expect([...document.querySelectorAll('.share-row')].at(-1)).toHaveTextContent('$10')
  expect(screen.getByText('/ $200')).toBeInTheDocument()
  expect(screen.queryByText('予算は未設定です')).toBeNull()
  expect(screen.queryByRole('button', { name: /予算を決める|編集/ })).toBeNull()
})
it.each([403, 404])('keeps readable allocation when spend and subscriptions are refused (%s)', async status => {
  show({ allocation: allocations, capabilities: ['budget', 'unitBudgets', 'orgProgress'], budgetStatus: status, accessStatus: status })
  expect(await screen.findByText('配っていない予算 $50')).toBeInTheDocument()
  await waitFor(() => expect(screen.queryByRole('heading', { name: '週次予算' })).toBeNull())
  expect(screen.queryByText(/に直接所属$/)).toBeNull()
  expect(screen.queryByRole('heading', { name: '契約' })).toBeNull()
  expect(screen.queryByRole('alert')).toBeNull()
})
it('keeps the spend breakdown and subscriptions after the unit-budget read fails', async () => {
  show({ allocationStatus: 503, capabilities: ['budget', 'unitBudgets', 'orgProgress'] })
  expect(await screen.findByRole('heading', { name: '制作チームの契約' })).toBeInTheDocument()
  expect(screen.getByRole('heading', { name: '使った金額の内訳' })).toBeInTheDocument()
  expect(screen.getAllByRole('alert').every(one => one.textContent?.includes('ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。'))).toBe(true)
})
const withUnitBudgets = { allocation: allocations, capabilities: ['budget', 'unitBudgets'] }
const ownLine = (): Element | undefined => [...document.querySelectorAll('.share-row')].find(row => row.textContent?.startsWith('デザインに直接所属'))
it.each(['failed', 'partial'] as const)('says on the unit’s own line that its spend is not known where its team’s answer is %s', async ownTeam => {
  show({ ...withUnitBudgets, ownTeam })
  await waitFor(() => expect(ownLine()).toHaveTextContent('使った金額は、まだ分かりません。'))
  expect(ownLine()).not.toHaveTextContent('$')
})
it('holds the unit’s own line in its shape while its team is being read', async () => {
  show({ ...withUnitBudgets, ownTeam: 'waits' })
  await screen.findByText('配っていない予算 $50')
  expect(ownLine()?.querySelector('[aria-busy="true"]')).not.toBeNull()
  expect(ownLine()).not.toHaveTextContent('$')
})
it('draws no line for a unit whose own team spent nothing', async () => {
  show({ ...withUnitBudgets, ownTeam: 'zero' })
  await waitFor(() => expect(document.querySelector('.budget-number')).not.toBeNull())
  await screen.findByText('配っていない予算 $50')
  await waitFor(() => expect(ownLine()).toBeUndefined())
})
it('marks partial unit spend and never calls the remaining amount exact', async () => {
  const allocation = { ...allocations, units: allocations.units.map(row => row.unit === 'design' ? { ...row, partial: true } : row) }
  show({ allocation, capabilities: ['budget', 'unitBudgets'] })
  expect(await screen.findByText('読めた金額だけを表示しています。')).toBeInTheDocument()
  expect(document.querySelector('.budget-number')).toHaveTextContent('$100')
  expect(screen.queryByText('残り $100')).toBeNull()
})
it('says no amount past the budget where the spend could be read only in part', async () => {
  const allocation = { ...allocations, units: allocations.units.map(row => row.unit === 'design' ? { ...row, capUsd: 100, spentUsd: 125, partial: true, exceeded: true, state: 'over' as const } : row) }
  show({ allocation, capabilities: ['budget', 'unitBudgets'] })
  expect(await screen.findByText('予算を超えています')).toBeInTheDocument()
  expect(screen.queryByText(/\$25/)).toBeNull()
})
it('uses the node spend state rather than deriving it from money', async () => {
  const allocation = { ...allocations, units: allocations.units.map(row => row.unit === 'design' ? { ...row, state: 'over' as const } : row) }
  show({ allocation, capabilities: ['budget', 'unitBudgets'] })
  expect(await screen.findByText('予算を超えています')).toBeInTheDocument()
})

it('says under the spend that no budget is set, with no button where the budget cannot be set', async () => {
  show()
  const sentence = await screen.findByText('予算は未設定です')
  await screen.findByText('$100')
  expect(sentence.compareDocumentPosition(document.querySelector('.budget-number')!) & Node.DOCUMENT_POSITION_PRECEDING).not.toBe(0)
  expect(screen.queryByRole('button', { name: '予算を決める' })).toBeNull()
})

it.each([100, 99, 100.0001])('keeps the node notice without a zero excess for spend %s', async spentUsd => {
  const allocation = { ...allocations, units: allocations.units.map(row => row.unit === 'design' ? { ...row, capUsd: 100, spentUsd, exceeded: true, state: 'over' as const } : row) }
  show({ allocation, capabilities: ['budget', 'unitBudgets'] })
  expect(await screen.findByText('予算を超えています')).toBeInTheDocument()
  expect(screen.queryByText(/^予算を \$/)).toBeNull()
})
it.each([[100.4, '$0.4'], [125, '$25']])('shows a positive unrounded excess for spend %s', async (spentUsd, excess) => {
  const allocation = { ...allocations, units: allocations.units.map(row => row.unit === 'design' ? { ...row, capUsd: 100, spentUsd, exceeded: true, state: 'over' as const } : row) }
  show({ allocation, capabilities: ['budget', 'unitBudgets'] })
  expect(await screen.findByText(`予算を ${excess} 超えています`)).toBeInTheDocument()
  // One line says it: the plain sentence does not stand beside it. The other line is of what was given to the units below.
  expect([...document.querySelectorAll('.budget-over')].map(line => line.textContent)).toEqual([`予算を ${excess} 超えています`, '配った予算の合計が、$50 多くなっています'])
  expect(screen.queryByText('予算を超えています')).toBeNull()
  expect(document.querySelector('.budget-number')).toHaveTextContent(`$${spentUsd}`)
})
