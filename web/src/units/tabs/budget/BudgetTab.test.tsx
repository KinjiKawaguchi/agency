import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createMemoryHistory, createRootRoute, createRoute, createRouter, RouterProvider } from '@tanstack/react-router'
import { act, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../../../api/client'
import { ApiProvider } from '../../../api/context'
import { I18nProvider } from '../../../i18n'
import { budgetChart, budgetFunding, teamBudget } from '../../../test/unitBudget'
import { POLL_MS } from '../../../api/queries'
import BudgetTab from './BudgetTab'

function show(options: { partial?: boolean; zero?: boolean; fundingStatus?: number; accessStatus?: number; fundingOutcome?: () => number | undefined; budgetStatus?: number; deniedChild?: boolean; differentWeek?: boolean; locale?: 'en' | 'ja'; capabilities?: string[]; wait?: Promise<void>; fail?: () => boolean } = {}) {
  const calls: string[] = []
  const api = createApiClient(async request => {
    const path = new URL(request.url).pathname
    calls.push(path)
    if (path === '/api/about') return Response.json({ capabilities: options.capabilities ?? ['budget', 'orgProgress'] })
    if (path.endsWith('/budget')) {
      if (options.budgetStatus !== undefined && (!options.deniedChild || path.includes('/lab/'))) return Response.json({ error: 'fixture budget refusal' }, { status: options.budgetStatus })
      await options.wait
      if (options.fail?.()) return Response.json({ error: 'fixture unavailable' }, { status: 503 })
      const amount = path.includes('/design/') ? 10 : path.includes('/product/') ? 30 : 60
      return Response.json(teamBudget(options.zero ? 0 : amount, options.partial === true && path.includes('/lab/'), options.differentWeek === true && path.includes('/lab/') ? '2026-12-07' : '2026-11-30'))
    }
    if (path === '/api/funding') return options.accessStatus === undefined ? Response.json(budgetFunding.funding) : Response.json({ error: 'fixture access refusal' }, { status: options.accessStatus })
    if (path.endsWith('/progress')) {
      const status = options.fundingOutcome?.() ?? options.fundingStatus
      return status !== undefined ? Response.json({ error: 'fixture funding failure' }, { status }) : Response.json(budgetFunding)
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
  it('draws the node’s week, subtree totals, exact mock words and only the home threshold', async () => {
    const { calls } = show()
    expect(await screen.findByText('$100')).toBeInTheDocument()
    expect(screen.getByText('この単位の週次予算は、まだ決まっていません。')).toBeInTheDocument()
    expect(screen.getByText(/11月30日 から/)).toBeInTheDocument()
    expect(screen.getByText('使った金額の内訳')).toBeInTheDocument()
    expect(screen.getByRole('link', { name: '調査' })).toHaveAttribute('href', '/org/acme/research?tab=budget')
    const home = (await screen.findByRole('heading', { name: '制作チームの契約' })).closest('article')!
    const remote = screen.getByRole('heading', { name: '調査チームの契約' }).closest('article')!
    expect(within(home).getByRole('meter', { name: '枠の 86% を使用、しきい値は 80%' })).toBeInTheDocument()
    expect(within(home).getByText('しきい値を超えています')).toBeInTheDocument()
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
    expect(await screen.findByRole('heading', { name: '週次予算と使った金額' })).toBeInTheDocument()
    expect(screen.queryByText('$0')).toBeNull()
    release()
    await waitFor(() => expect(document.querySelector('.budget-number')).toHaveTextContent('$0'))
    expect(screen.queryByRole('heading', { name: '契約' })).toBeNull()
  })
  it('keeps spend and offers retry when funding is temporarily unavailable', async () => {
    show({ fundingStatus: 503 })
    expect(await screen.findByText('$100')).toBeInTheDocument()
    expect(await screen.findByRole('alert')).toHaveTextContent('fixture funding failure')
    expect(screen.getByText('$100')).toBeInTheDocument()
  })
  it('offers a real retry after every budget read fails', async () => {
    let fail = true
    const user = userEvent.setup()
    show({ fail: () => fail })
    expect(await screen.findByRole('alert')).toHaveTextContent('fixture unavailable')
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
    ['ja', 'デザイン、プロダクトの設計と改善、海外の調査は、ほかと別の週の金額を返したため、合計には足していません。'],
    ['en', 'デザイン, プロダクトの設計と改善 and 海外の調査 answered for a different week, so their amounts are not added to the total.'],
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
      await waitFor(() => expect(screen.queryByRole('heading', { name: '週次予算と使った金額' })).toBeNull())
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
    expect(await screen.findByRole('alert')).toHaveTextContent('fixture unavailable')
    expect(await screen.findByRole('heading', { name: '制作チームの契約' })).toBeInTheDocument()
    expect(document.querySelector('.budget-number')).toBeNull()
    fail = false
    await user.click(screen.getByRole('button', { name: 'もう一度試す' }))
    expect(await screen.findByText('$100')).toBeInTheDocument()
    expect(calls.filter(path => path.endsWith('/progress'))).toHaveLength(1)
  })

})
