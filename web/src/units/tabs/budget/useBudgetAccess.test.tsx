import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { createApiClient } from '../../../api/client'
import { ApiProvider } from '../../../api/context'
import { POLL_MS } from '../../../api/queries'
import { budgetChart, budgetFunding, teamBudget } from '../../../test/unitBudget'
import { useBudgetAccess } from './useBudgetAccess'

function probe(options: { allocation?: number; budget?: number; owner?: number; funding?: number; about?: number | 'hangs'; capabilities?: readonly string[]; waitBudget?: Promise<void>; waitFunding?: Promise<void> } = {}) {
  const calls: string[] = []
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const api = createApiClient(async request => {
    const path = new URL(request.url).pathname
    calls.push(path)
    const answer = (data: unknown, status?: number) => status === undefined ? Response.json(data) : Response.json({ error: 'fixture refusal' }, { status })
    if (path === '/api/about' && options.about === 'hangs') return new Promise<Response>(() => undefined)
    if (path === '/api/about' && typeof options.about === 'number') return answer({}, options.about)
    if (path === '/api/about') return Response.json({ capabilities: options.capabilities ?? ['budget', 'orgProgress'] })
    if (path === '/api/funding') return answer(budgetFunding.funding, options.owner)
    if (path.endsWith('/progress')) {
      await options.waitFunding
      return answer(budgetFunding, path.includes('/other/') ? 404 : options.funding)
    }
    if (path === '/api/orgs/acme/budget') return answer({ org: 'acme', weekStart: '2026-11-30', generatedAt: '2026-12-01T00:00:00Z', total: { spentUsd: 0 }, units: [] }, options.allocation)
    if (path.endsWith('/budget')) {
      await options.waitBudget
      return answer(teamBudget(10), path.includes('/other/') || path.includes('/lab/') ? 403 : options.budget)
    }
    throw new Error(`Unexpected fixture call: ${path}`)
  })
  const wrapper = ({ children }: { children: ReactNode }) => <ApiProvider client={api}><QueryClientProvider client={client}>{children}</QueryClientProvider></ApiProvider>
  const hook = renderHook(useBudgetAccess, { wrapper, initialProps: { org: 'acme', chart: budgetChart, unit: 'product' } })
  return { ...hook, client, calls }
}

describe('budget tab access per part', () => {
  it.each([
    ['owner', {}, 'available'],
    ['org reader', { owner: 403 }, 'available'],
    ['org reader without owner org', { owner: 404 }, 'available'],
    ['answerer', { budget: 403, owner: 403 }, 'none'],
    ['missing org', { budget: 404, funding: 404 }, 'none'],
    ['subscriptions only', { budget: 403 }, 'available'],
    ['spend outage', { budget: 503, owner: 403 }, 'unknown'],
    ['funding outage', { budget: 403, funding: 503 }, 'unknown'],
    ['unsupported', { capabilities: [] }, 'none'],
    ['budget only', { capabilities: ['budget'] }, 'available'],
    ['funding only', { capabilities: ['orgProgress'] }, 'available'],
  ] as const)('returns the readable parts for %s', async (_name, options, expected) => {
    const { result, client } = probe(options)
    await waitFor(() => expect(result.current).toBe(expected))
    client.clear()
  })

  it('does not wait for subscriptions when spend is readable', async () => {
    let release!: () => void
    const waitFunding = new Promise<void>(resolve => { release = resolve })
    const { result, client } = probe({ waitFunding })
    expect(result.current).toBe('loading')
    await waitFor(() => expect(result.current).toBe('available'))
    await act(async () => { release(); await waitFunding })
    client.clear()
  })

  it('does not wait for spend when subscriptions are readable', async () => {
    let release!: () => void
    const waitBudget = new Promise<void>(resolve => { release = resolve })
    const { result, client } = probe({ waitBudget })
    await waitFor(() => expect(result.current).toBe('available'))
    await act(async () => { release(); await waitBudget })
    client.clear()
  })

  it('checks the selected unit and org instead of reusing another unit’s access', async () => {
    const { result, rerender, client } = probe({ owner: 403 })
    await waitFor(() => expect(result.current).toBe('available'))
    rerender({ org: 'acme', chart: budgetChart, unit: 'lab' })
    await waitFor(() => expect(result.current).toBe('none'))
    rerender({ org: 'other', chart: budgetChart, unit: 'product' })
    await waitFor(() => expect(result.current).toBe('none'))
    rerender({ org: 'acme', chart: budgetChart, unit: 'product' })
    await waitFor(() => expect(result.current).toBe('available'))
    client.clear()
  })

  it.each([403, 404])('does not poll either refused part after %s', async status => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    try {
      const { result, client, calls } = probe({ budget: status, funding: status })
      await waitFor(() => expect(result.current).toBe('none'))
      await act(async () => { await vi.advanceTimersByTimeAsync(POLL_MS * 3) })
      expect(calls.filter(path => path.endsWith('/budget'))).toHaveLength(1)
      expect(calls.filter(path => path.endsWith('/progress'))).toHaveLength(1)
      expect(calls.filter(path => path === '/api/funding')).toHaveLength(1)
      client.clear()
    } finally { vi.useRealTimers() }
  })
  it('is not known when the node would not say what it offers, and is being decided while it has not', async () => {
    const failed = probe({ about: 503 })
    await waitFor(() => expect(failed.result.current).toBe('unknown'))
    failed.client.clear()
    const waiting = probe({ about: 'hangs' })
    await new Promise(settle => setTimeout(settle, 30))
    expect(waiting.result.current).toBe('loading')
    waiting.client.clear()
  })

  it('still reads the funding of an org when the owner probe failed, to say why it cannot be read', async () => {
    const { result, client, calls } = probe({ budget: 403, owner: 503 })
    await waitFor(() => expect(result.current).toBe('available'))
    expect(calls.filter(path => path.endsWith('/progress'))).toHaveLength(1)
    client.clear()
  })

  it('reads the allocation of a unit that has units under it, and not of one that has none', async () => {
    const parent = probe({ capabilities: ['unitBudgets'] })
    parent.rerender({ org: 'acme', chart: budgetChart, unit: 'design' })
    await waitFor(() => expect(parent.result.current).toBe('available'))
    parent.client.clear()
    const leaf = probe({ capabilities: ['unitBudgets'] })
    leaf.rerender({ org: 'acme', chart: budgetChart, unit: 'lab' })
    await waitFor(() => expect(leaf.result.current).toBe('none'))
    expect(leaf.calls).not.toContain('/api/orgs/acme/budget')
    leaf.client.clear()
  })

  it('does not infer budget access from an empty subtree', async () => {
    const { result, rerender, client } = probe({ owner: 403 })
    await waitFor(() => expect(result.current).toBe('available'))
    rerender({ org: 'acme', chart: { ...budgetChart, units: [] }, unit: 'empty' })
    await waitFor(() => expect(result.current).toBe('none'))
    client.clear()
  })

})

it.each([['available', undefined], ['none', 403], ['none', 404], ['unknown', 503]] as const)('includes allocation access: %s (%s)', async (expected, allocation) => {
  const { result, rerender, client } = probe({ capabilities: ['unitBudgets'], allocation })
  rerender({ org: 'acme', chart: budgetChart, unit: 'design' })
  await waitFor(() => expect(result.current).toBe(expected))
  client.clear()
})
