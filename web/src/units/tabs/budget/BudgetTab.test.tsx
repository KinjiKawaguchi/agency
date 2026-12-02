import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createMemoryHistory, createRootRoute, createRoute, createRouter, RouterProvider } from '@tanstack/react-router'
import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../../../api/client'
import { ApiProvider } from '../../../api/context'
import { I18nProvider } from '../../../i18n'
import { budgetChart, budgetFunding, teamBudget } from '../../../test/unitBudget'
import BudgetTab from './BudgetTab'

function show(options: { partial?: boolean; zero?: boolean; fundingFails?: boolean; capabilities?: string[]; wait?: Promise<void>; fail?: () => boolean } = {}) {
  const calls: string[] = []
  const api = createApiClient(async request => {
    const path = new URL(request.url).pathname
    calls.push(path)
    if (path === '/api/about') return Response.json({ capabilities: options.capabilities ?? ['budget', 'orgProgress'] })
    if (path.endsWith('/budget')) {
      await options.wait
      if (options.fail?.()) return Response.json({ error: 'fixture unavailable' }, { status: 503 })
      const amount = path.includes('/design/') ? 10 : path.includes('/product/') ? 30 : 60
      return Response.json(teamBudget(options.zero ? 0 : amount, options.partial === true && path.includes('/lab/')))
    }
    if (path.endsWith('/progress')) return options.fundingFails ? Response.json({ error: 'fixture funding refusal' }, { status: 403 }) : Response.json(budgetFunding)
    throw new Error(`Unexpected fixture call: ${path}`)
  })
  const root = createRootRoute()
  const route = createRoute({ getParentRoute: () => root, path: '/units', component: () => <BudgetTab org="acme" chart={budgetChart} unit="design" /> })
  const history = createMemoryHistory({ initialEntries: ['/units'] })
  const router = createRouter({ routeTree: root.addChildren([route]), history })
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  render(<I18nProvider initial="ja"><ApiProvider client={api}><QueryClientProvider client={client}><RouterProvider router={router} /></QueryClientProvider></ApiProvider></I18nProvider>)
  return { calls, client }
}

describe('the budget tab', () => {
  it('draws the node’s week, subtree totals, exact mock words and only the home threshold', async () => {
    const { calls } = show()
    expect(await screen.findByText('$100')).toBeInTheDocument()
    expect(screen.getByText('この単位の週ごとの予算は、まだ決まっていません。')).toBeInTheDocument()
    expect(screen.getByText(/11月30日 から/)).toBeInTheDocument()
    expect(screen.getByText('使った金額の内訳')).toBeInTheDocument()
    expect(screen.getByRole('link', { name: '調査' })).toHaveAttribute('href', '/units?org=acme&unit=research')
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
    expect(screen.getByText('海外の調査チームの使った金額は、ここでは読めません。')).toBeInTheDocument()
    expect(screen.getByText('読めた金額だけを表示しています。')).toBeInTheDocument()
    expect(screen.getByText('使った金額は、まだわかりません。')).toBeInTheDocument()
  })
  it('keeps fixed words while loading values and does not show subscriptions for real zero', async () => {
    let release!: () => void
    const wait = new Promise<void>(resolve => { release = resolve })
    const { calls } = show({ wait, zero: true })
    expect(await screen.findByRole('heading', { name: '今週の予算と使った金額' })).toBeInTheDocument()
    expect(screen.queryByText('$0')).toBeNull()
    release()
    await waitFor(() => expect(document.querySelector('.budget-number')).toHaveTextContent('$0'))
    expect(screen.queryByRole('heading', { name: '契約' })).toBeNull()
    expect(calls.some(path => path.endsWith('/progress'))).toBe(false)
  })
  it('does not hide spend when the owner-only funding read is refused', async () => {
    show({ fundingFails: true })
    expect(await screen.findByText('$100')).toBeInTheDocument()
    expect(await screen.findByRole('alert')).toHaveTextContent('fixture funding refusal')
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
})
