import { focusManager, QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createMemoryHistory, createRootRoute, createRoute, createRouter, RouterProvider } from '@tanstack/react-router'
import { act, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { UnitBudget, UnitBudgets } from '@/api/clientApi'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { POLL_MS } from '@/api/queries'
import { I18nProvider } from '@/i18n'
import '@/i18n/areas/unitBudget'
import { budgetChart } from '@/test/unitBudget'
import { Allocation } from './Allocation'
import { allocationOf } from './allocationModel'

const answer = (parent: Partial<UnitBudget> = { capUsd: 100, state: 'ok', givenUsd: 60 }, child: Partial<UnitBudget> = { capUsd: 60, state: 'ok' }): UnitBudgets => ({
  org: 'acme', weekStart: '2026-11-30', generatedAt: '2026-12-01T00:00:00Z', total: { spentUsd: 10 },
  units: [{ unit: 'design', spentUsd: 10, ...parent }, { unit: 'product', spentUsd: 5, ...child }, { unit: 'research', spentUsd: 5 }],
})
function show(data = answer(), options: { unit?: string; wait?: Promise<void>; status?: () => number; locale?: 'en' | 'ja' } = {}) {
  const send = vi.fn(async () => {
    await options.wait
    const status = options.status?.() ?? 200
    return Response.json(status === 200 ? data : { error: 'fixture allocation failure' }, { status })
  })
  const root = createRootRoute()
  const route = createRoute({ getParentRoute: () => root, path: '/org/{-$org}/{-$unit}', component: () => <Allocation org="acme" chart={budgetChart} unit={options.unit ?? 'design'} /> })
  const router = createRouter({ routeTree: root.addChildren([route]), history: createMemoryHistory({ initialEntries: ['/org/acme/design'] }) })
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  render(<I18nProvider initial={options.locale ?? 'ja'}><ApiProvider client={createApiClient(send)}><QueryClientProvider client={client}><RouterProvider router={router} /></QueryClientProvider></ApiProvider></I18nProvider>)
  return { send, client }
}

it('shows direct children on one scale, their budget shares and the node’s total', async () => {
  show()
  // The part has its name while it is read too, so what is waited for is the sentence and not the region.
  const sentence = await screen.findByText('この単位の週次予算 $100 のうち、$60 を下の単位に配っています。残り $40。右の % は、この単位の予算に対する割合です。')
  const region = screen.getByRole('region', { name: '予算の配分' })
  expect(region).toContainElement(sentence)
  expect(within(region).getByRole('link', { name: '調査' })).toHaveAttribute('href', '/org/acme/research?tab=budget')
  expect(within(region).queryByText('海外の調査')).toBeNull()
  expect(within(region).getByText('60%')).toBeInTheDocument()
  expect(within(region).getByText('未設定')).toBeInTheDocument()
  expect(within(region).getAllByRole('meter').map(one => one.getAttribute('aria-valuemax'))).toEqual(['100', '100'])
})
it('uses the enlarged frame and a named 100% mark when the node says over-allocated', async () => {
  show(answer({ capUsd: 50, state: 'ok', givenUsd: 60, exceeded: true }))
  expect(await screen.findByText('配った分が、この単位の予算を超えています')).toBeInTheDocument()
  expect(screen.getByText('下の単位の予算の合計 $60、この単位の予算 $50。')).toBeInTheDocument()
  expect(screen.getByText('120%')).toBeInTheDocument()
  expect(screen.getByText('この単位の予算 $50（100%）')).toBeInTheDocument()
  expect(screen.getAllByRole('meter').map(one => one.getAttribute('aria-valuemax'))).toEqual(['60', '60'])
  expect(document.querySelector('.gauge-caution')).not.toBeNull()
})
it('names the child total when the parent has no budget, with no percentage', async () => {
  show(answer({ givenUsd: 60 }))
  expect(await screen.findByText('この単位の週次予算は、まだ決まっていません。棒の右端は、下の単位に配った合計です。')).toBeInTheDocument()
  expect(screen.getAllByText('配った合計 $60')).toHaveLength(1)
  expect(document.querySelector('.budget-allocation .budget-scale')).not.toBeNull()
  expect(screen.queryByText(/%/)).toBeNull()
})
it('keeps all-unset distinct from a genuine zero and avoids a fictional numeric scale', async () => {
  show(answer({}, {}))
  expect(await screen.findByText('この単位の予算が決まると、下の単位への配分が、ここで見えます。')).toBeInTheDocument()
  expect(screen.getAllByText('未設定')).toHaveLength(2)
  expect(screen.queryByRole('meter')).toBeNull()
  expect(screen.queryByText('$0')).toBeNull()
})
it('draws a decided zero as $0, without dividing by zero', async () => {
  show(answer({ capUsd: 0, state: 'ok', givenUsd: 0 }, { capUsd: 0, state: 'ok' }))
  expect(await screen.findByText('—')).toBeInTheDocument()
  expect(screen.getAllByText('$0').length).toBeGreaterThan(0)
  expect(screen.getAllByText('未設定')).toHaveLength(1)
  expect(screen.queryByText(/NaN|Infinity/)).toBeNull()
})
it('keeps the heading and child names while amounts are loading', async () => {
  let release!: () => void
  const wait = new Promise<void>(resolve => { release = resolve })
  show(answer(), { wait })
  expect(await screen.findByRole('heading', { name: '予算の配分' })).toBeInTheDocument()
  expect(screen.getByText('調査')).toBeInTheDocument()
  expect(screen.queryByText('$0')).toBeNull()
  expect(screen.queryByText('未設定')).toBeNull()
  release()
  expect(await screen.findByText('60%')).toBeInTheDocument()
})
it('does not read or draw allocation for a leaf', async () => {
  const { send } = show(answer(), { unit: 'lab' })
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)) })
  expect(screen.queryByRole('heading')).toBeNull()
  expect(send).not.toHaveBeenCalled()
})
it.each([403, 404])('hides an unreadable allocation and stops polling after %s', async status => {
  vi.useFakeTimers({ shouldAdvanceTime: true })
  focusManager.setFocused(true)
  try {
    const { send, client } = show(answer(), { status: () => status })
    await waitFor(() => expect(client.getQueryData(['unit-budgets', 'acme'])).toEqual({ status: 'none' }))
    await act(async () => { await vi.advanceTimersByTimeAsync(POLL_MS * 3) })
    await waitFor(() => expect(screen.queryByRole('heading')).toBeNull())
    expect(screen.queryByRole('alert')).toBeNull()
    expect(send).toHaveBeenCalledTimes(1)
    client.clear()
  } finally { focusManager.setFocused(undefined); vi.useRealTimers() }
})
it('offers a working retry for a temporary allocation failure', async () => {
  let status = 503
  show(answer(), { status: () => status })
  expect(await screen.findByRole('alert')).toHaveTextContent('ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。')
  status = 200
  await userEvent.setup().click(screen.getByRole('button', { name: 'もう一度試す' }))
  expect(await screen.findByText('60%')).toBeInTheDocument()
})
it('uses the approved English empty words', async () => {
  show(answer({}, {}), { locale: 'en' })
  expect(await screen.findByText('Once this unit has a weekly budget, how it is shared with the units below shows here.')).toBeInTheDocument()
  expect(screen.getAllByText('Not set')).toHaveLength(2)
})
it('does not fabricate a zero for a missing parent or child row', () => {
  const data = answer()
  for (const unit of ['design', 'research']) {
    expect(() => allocationOf(budgetChart, 'design', { ...data, units: data.units.filter(row => row.unit !== unit) })).toThrow('missing')
  }
})
it('takes the total and excess flag from the node, not the visible child rows', () => {
  const split = allocationOf(budgetChart, 'design', answer({ capUsd: 100, state: 'ok', givenUsd: 80 }))
  expect(split.given).toBe(80)
  expect(split.end).toBe(100)
  expect(split.budget.exceeded).toBeUndefined()
})
