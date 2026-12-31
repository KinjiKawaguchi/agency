// @vitest-environment jsdom
import { focusManager, QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { I18nProvider } from '@/i18n'
import { useAgentPlan, type AgentPlace, type AgentPlanReading } from './useAgentPlan'

/** A failure that is said: `{}` would also match no failure at all. */
const SAID = { why: expect.any(String) }
const APP: AgentPlace = { org: 'acme', team: 'app', name: 'lead' }
const WEB: AgentPlace = { org: 'acme', team: 'web', name: 'lead' }

const json = (body: unknown, status = 200): Response => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const refusal = (status: number) => () => json({ error: 'no' }, status)
const never = () => new Promise<Response>(() => undefined)

const step = { id: 'a', title: 'Step a', state: 'todo', isWithheld: false, changedAt: '2026-11-24T11:00:00Z', isUnchanged: false, spans: [], steps: [] }
const answer = (team: string, steps: readonly object[]) => () =>
  json({ org: 'acme', team, generatedAt: '2026-11-24T12:00:00Z', since: '2026-11-24T00:00:00Z', agents: [{ name: 'lead', steps, runs: [], requests: [], isUnreadable: false }] })

type Answer = () => Response | Promise<Response>

/** The hook over a node whose answer for each team is taken from `node` when the team is asked, with the teams asked in order. */
function reading(node: Partial<Record<string, Answer>>, places: readonly AgentPlace[] = [APP]) {
  const asked: string[] = []
  const api = createApiClient(async (request) => {
    const team = new URL(request.url, 'http://mock.local').pathname.split('/')[5] ?? ''
    asked.push(team)
    return (node[team] ?? never)()
  })
  const client = new QueryClient({ defaultOptions: { queries: { retry: false, refetchOnWindowFocus: true } } })
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={client}>
      <ApiProvider client={api}>
        <I18nProvider initial="en">{children}</I18nProvider>
      </ApiProvider>
    </QueryClientProvider>
  )
  const seen: AgentPlanReading['status'][] = []
  const hook = renderHook(
    () => {
      const now = useAgentPlan(places)
      seen.push(now.status)
      return now
    },
    { wrapper },
  )
  const poll = () => act(() => void client.refetchQueries({ queryKey: ['timelines'] }))
  return { ...hook, asked, seen, poll }
}

const comeBack = () =>
  act(() => {
    focusManager.setFocused(false)
    focusManager.setFocused(true)
  })

describe('the plan of an agent, asked again and again', () => {
  afterEach(() => focusManager.setFocused(undefined))

  it('stays away while a team that is not there is asked again', async () => {
    let next: Answer = refusal(404)
    const { result, seen, asked, poll } = reading({ app: () => next() })
    await waitFor(() => expect(result.current.status).toBe('hidden'))
    next = never
    const before = seen.length
    poll()
    await waitFor(() => expect(asked).toHaveLength(2))
    expect(seen.slice(before)).not.toContain('loading')
    expect(result.current.status).toBe('hidden')
  })

  it('does not ask a viewer it refused again when the window comes back', async () => {
    const { result, asked } = reading({ app: refusal(403), web: answer('web', [step]) }, [APP, WEB])
    await waitFor(() => expect(result.current.status).toBe('ready'))
    comeBack()
    await waitFor(() => expect(asked.filter((team) => team === 'web')).toHaveLength(2))
    expect(asked.filter((team) => team === 'app')).toHaveLength(1)
  })

  it('keeps the plan of one team while another that failed is asked again', async () => {
    let next: Answer = refusal(503)
    const { result, seen, asked, poll } = reading({ app: () => next(), web: answer('web', [step]) }, [APP, WEB])
    await waitFor(() => expect(result.current).toMatchObject({ status: 'ready', plans: [{ team: 'web' }] }))
    next = never
    const before = seen.length
    poll()
    await waitFor(() => expect(asked.filter((team) => team === 'app')).toHaveLength(2))
    expect(seen.slice(before)).not.toContain('loading')
    expect(result.current).toMatchObject({ status: 'ready', plans: [{ team: 'web' }], failed: SAID })
  })

  it('asks again, when told to, a team whose earlier answer is kept', async () => {
    let next: Answer = answer('app', [step])
    const { result, asked, poll } = reading({ app: () => next() })
    await waitFor(() => expect(result.current.status).toBe('ready'))
    next = refusal(503)
    poll()
    await waitFor(() => expect(result.current).toMatchObject({ failed: SAID }))
    next = answer('app', [step])
    const { failed } = result.current as Extract<AgentPlanReading, { status: 'ready' }>
    act(() => failed?.retry())
    await waitFor(() => expect(asked).toHaveLength(3))
    await waitFor(() => expect(result.current).toMatchObject({ status: 'ready', failed: undefined }))
  })

  it('is not there when a team is left out and the others have no plan', async () => {
    const { result } = reading({ app: refusal(403), web: answer('web', []) }, [APP, WEB])
    await waitFor(() => expect(result.current.status).toBe('hidden'))
  })

  it('is not whole when a team could not be read and the others have no plan', async () => {
    const { result } = reading({ app: refusal(503), web: answer('web', []) }, [APP, WEB])
    await waitFor(() => expect(result.current).toMatchObject({ status: 'ready', plans: [], isWhole: false, failed: SAID }))
  })

  it('is whole when every team answered', async () => {
    const { result } = reading({ app: answer('app', []), web: answer('web', []) }, [APP, WEB])
    await waitFor(() => expect(result.current).toMatchObject({ status: 'ready', plans: [], isWhole: true }))
  })
})
