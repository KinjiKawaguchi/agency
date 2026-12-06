// @vitest-environment jsdom
import { focusManager, QueryClient, QueryObserver } from '@tanstack/react-query'
import sample from '../../../../../testdata/unitbudgets.sample.json'
import { createApiClient } from '../../../api/client'
import { ApiError } from '../../../api/errors'
import { MalformedAnswer } from '../../../api/malformedAnswer'
import { readUnitBudgets } from './unitBudgetAnswers'
import { unitBudgetsQuery } from './unitBudgets'

const json = (value: unknown, status = 200) => new Response(JSON.stringify(value), { status, headers: { 'content-type': 'application/json' } })

it('reads the node sample without turning absent budgets into zero or partial spend into exact spend', () => {
  const answer = readUnitBudgets(sample, 'acme')
  expect(answer).toEqual(sample)
  expect(answer.units.find(row => row.unit === 'app-ios')).not.toHaveProperty('capUsd')
  expect(answer.units.find(row => row.unit === 'studio')).toEqual({ unit: 'studio', spentUsd: 0 })
  expect(answer.total.partial).toBe(true)
  expect(answer.units.find(row => row.unit === 'dev')?.exceeded).toBe(true)
})

it('keeps the node state rather than computing one from money', () => {
  const total = { ...sample.total, state: 'warning' }
  expect(readUnitBudgets({ ...sample, total }, 'acme').total.state).toBe('warning')
})

it.each([
  { org: 'another' }, { weekStart: '2026-02-30' }, { weekStart: 'not a date' }, { generatedAt: 'never' },
  { units: null }, { units: [sample.units[0], sample.units[0]] },
  { total: { ...sample.total, unit: 'product' } }, { total: { ...sample.total, givenUsd: 0 } },
])('refuses malformed answers: %j', patch => {
  expect(() => readUnitBudgets({ ...sample, ...patch }, 'acme')).toThrow(MalformedAnswer)
})

it.each([
  { spentUsd: -1 }, { spentUsd: NaN }, { spentUsd: Infinity }, { spentUsd: undefined },
  { capUsd: 0.5 }, { capUsd: -1 }, { givenUsd: Number.MAX_SAFE_INTEGER + 1 },
  { unit: undefined }, { unit: '' }, { capUsd: undefined }, { state: undefined }, { state: 'unknown' },
  { partial: false }, { partial: 'true' }, { givenUsd: 1001 }, { exceeded: true },
])('refuses an invalid row: %j', patch => {
  expect(() => readUnitBudgets({ ...sample, units: [{ ...sample.units[0], ...patch }] }, 'acme')).toThrow(MalformedAnswer)
})

it('uses the authenticated client route and reports a bad answer as a failed read', async () => {
  const send = vi.fn(async (request: Request) => {
    expect(new URL(request.url).pathname).toBe('/api/orgs/acme/budget')
    return json({ ...sample, org: 'wrong' })
  })
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  try {
    await expect(client.fetchQuery(unitBudgetsQuery(createApiClient(send), 'acme'))).rejects.toMatchObject({ status: 503 })
    expect(send).toHaveBeenCalledTimes(1)
  } finally { client.clear() }
})

it.each([403, 404])('quietly stops automatic reads after %s', async status => {
  const send = vi.fn(async () => json({ error: 'not readable' }, status))
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  try {
    const options = unitBudgetsQuery(createApiClient(send), 'acme')
    expect(await client.fetchQuery(options)).toEqual({ status: 'none' })
    expect(await client.fetchQuery(options)).toEqual({ status: 'none' })
    expect(send).toHaveBeenCalledTimes(1)
  } finally { client.clear() }
})

it('does not hide a temporary node failure as a refusal', async () => {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  try {
    const api = createApiClient(async () => json({ error: 'unavailable' }, 503))
    await expect(client.fetchQuery(unitBudgetsQuery(api, 'acme'))).rejects.toBeInstanceOf(ApiError)
  } finally { client.clear() }
})

it('does not schedule another read while a refused query remains observed', async () => {
  vi.useFakeTimers()
  focusManager.setFocused(true)
  const send = vi.fn(async () => json({ error: 'not readable' }, 403))
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const observer = new QueryObserver(client, unitBudgetsQuery(createApiClient(send), 'acme'))
  const unsubscribe = observer.subscribe(() => undefined)
  try {
    await vi.advanceTimersByTimeAsync(1)
    expect(observer.getCurrentResult().data).toEqual({ status: 'none' })
    await vi.advanceTimersByTimeAsync(90_000)
    expect(send).toHaveBeenCalledTimes(1)
  } finally {
    unsubscribe(); client.clear(); focusManager.setFocused(undefined); vi.useRealTimers()
  }
})
