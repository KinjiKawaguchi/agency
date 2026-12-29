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
import type { OwnSpend } from './budgetModel'

const answer = (parent: Partial<UnitBudget> = { capUsd: 100, state: 'ok', givenUsd: 60 }, child: Partial<UnitBudget> = { capUsd: 60, state: 'ok' }): UnitBudgets => ({
  org: 'acme', weekStart: '2026-11-30', generatedAt: '2026-12-01T00:00:00Z', total: { spentUsd: 10 },
  units: [{ unit: 'design', spentUsd: 10, ...parent }, { unit: 'product', spentUsd: 5, ...child }, { unit: 'research', spentUsd: 5 }],
})
function show(data = answer(), options: { unit?: string; wait?: Promise<void>; status?: () => number; locale?: 'en' | 'ja'; own?: OwnSpend } = {}) {
  const send = vi.fn(async () => {
    await options.wait
    const status = options.status?.() ?? 200
    return Response.json(status === 200 ? data : { error: 'fixture allocation failure' }, { status })
  })
  const root = createRootRoute()
  const route = createRoute({ getParentRoute: () => root, path: '/org/{-$org}/{-$unit}', component: () => <Allocation org="acme" chart={budgetChart} unit={options.unit ?? 'design'} own={options.own} /> })
  const router = createRouter({ routeTree: root.addChildren([route]), history: createMemoryHistory({ initialEntries: ['/org/acme/design'] }) })
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  render(<I18nProvider initial={options.locale ?? 'ja'}><ApiProvider client={createApiClient(send)}><QueryClientProvider client={client}><RouterProvider router={router} /></QueryClientProvider></ApiProvider></I18nProvider>)
  return { send, client }
}

/** What each line of the list reads, its parts joined by spaces. */
const lines = () => [...document.querySelectorAll('.share-row')].map(row => [...row.children].map(part => part.textContent).join(' ').trim())
const meters = () => screen.queryAllByRole('meter').map(one => [one.getAttribute('aria-valuenow'), one.getAttribute('aria-valuemax')])

it('shows each direct child with what it spent of its own budget, and what is left to give', async () => {
  show()
  // The part has its name while it is read too, so what is waited for is what is left and not the region.
  const left = await screen.findByText('配っていない予算 $40')
  const region = screen.getByRole('region', { name: '内訳' })
  expect(region).toContainElement(left)
  expect(within(region).getByRole('link', { name: '調査' })).toHaveAttribute('href', '/org/acme/research?tab=budget')
  expect(within(region).queryByText('海外の調査')).toBeNull()
  expect(lines()).toEqual([expect.stringMatching(/\$5 \/ \$60$/), expect.stringMatching(/\$5 \/ 未設定$/)])
  // A child with no budget has a bar with nothing to measure against.
  expect(meters()).toEqual([['5', '60']])
  expect(within(region).queryByText(/%/)).toBeNull()
})
it('draws the unit’s own line under the children, with no bar', async () => {
  show(answer(), { own: { state: 'read', amount: 7 } })
  await screen.findByText('配っていない予算 $40')
  expect(lines().at(-1)).toBe('デザインに直接所属  $7')
  expect(meters()).toHaveLength(1)
})
it('marks a child that could not be read whole', async () => {
  show(answer(undefined, { capUsd: 60, state: 'ok', partial: true }))
  await screen.findByText('配っていない予算 $40')
  expect(lines()[0]).toMatch(/\$5\* \/ \$60$/)
})
it.each(['warning', 'over'] as const)('takes how a child stands from the node: %s', async state => {
  show(answer(undefined, { capUsd: 60, state }))
  await screen.findByText('配っていない予算 $40')
  expect([...document.querySelectorAll('.share-row')].map(row => row.getAttribute('data-stand'))).toEqual([state, null])
})
it('fills the whole bar for a child that spent past its budget', async () => {
  show(answer(undefined, { capUsd: 4, state: 'over' }))
  await screen.findByText('配っていない予算 $40')
  expect(meters()).toEqual([['5', '5']])
})
it('says that more was given than the unit has, and then nothing is left to say', async () => {
  show(answer({ capUsd: 50, state: 'ok', givenUsd: 60, exceeded: true }))
  expect(await screen.findByText('配った分が、このチームの予算を超えています')).toBeInTheDocument()
  expect(screen.getByText('下のチームの予算の合計 $60、このチームの予算 $50。')).toBeInTheDocument()
  expect(screen.queryByText(/配っていない予算/)).toBeNull()
})
it('says nothing of what is left to give where the unit has no budget', async () => {
  show(answer({ givenUsd: 60 }))
  await screen.findByRole('link', { name: '調査' })
  await waitFor(() => expect(meters()).toHaveLength(1))
  expect(screen.queryByText(/配っていない予算/)).toBeNull()
})
it('keeps no budget distinct from a genuine zero', async () => {
  show(answer({}, {}))
  await waitFor(() => expect(lines()[0]).toMatch(/\$5 \/ 未設定$/))
  expect(screen.queryByRole('meter')).toBeNull()
  expect(screen.queryByText(/\$0/)).toBeNull()
})
it('draws a decided zero as $0, without dividing by zero', async () => {
  show(answer({ capUsd: 0, state: 'ok', givenUsd: 0 }, { capUsd: 0, state: 'ok' }))
  expect(await screen.findByText('配っていない予算 $0')).toBeInTheDocument()
  expect(lines()[0]).toMatch(/\$5 \/ \$0$/)
  expect(document.body).not.toHaveTextContent(/NaN|Infinity/)
})
it('keeps the heading and child names while amounts are loading', async () => {
  let release!: () => void
  const wait = new Promise<void>(resolve => { release = resolve })
  show(answer(), { wait })
  expect(await screen.findByRole('heading', { name: '内訳' })).toBeInTheDocument()
  expect(screen.getByText('調査')).toBeInTheDocument()
  expect(screen.queryByText(/\$/)).toBeNull()
  expect(screen.queryByText('未設定')).toBeNull()
  release()
  expect(await screen.findByText('配っていない予算 $40')).toBeInTheDocument()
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
  expect(await screen.findByText('配っていない予算 $40')).toBeInTheDocument()
})
it('says in English what is left to give and which child has no budget', async () => {
  show(answer(), { locale: 'en' })
  expect(await screen.findByText('$40 not given out')).toBeInTheDocument()
  expect(lines()[1]).toMatch(/\$5 \/ Not set$/)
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
  expect(split.budget.exceeded).toBeUndefined()
})
