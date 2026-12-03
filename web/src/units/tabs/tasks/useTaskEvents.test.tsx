import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { createApiClient } from '../../../api/client'
import { createTestNode } from '../../../test/testDevice'
import { TabProviders } from './TabProviders'
import { EVENTS_HOURS, NEWEST_EVENTS, useTeamEvents } from './useTaskEvents'

const json = (body: unknown) => new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } })

/** A node that answers each team's activity with one event named for the team, and keeps the addresses it was asked at. */
function node(isCut = false) {
  const asked: URL[] = []
  const test = createTestNode({ moreOrgs: false })
  const client = createApiClient(async (request) => {
    const url = new URL(request.url)
    const found = /\/teams\/([^/]+)\/activity$/.exec(url.pathname)
    if (found === null) return test.handle(request)
    asked.push(url)
    const team = found[1] as string
    return json({ org: 'acme', team, generatedAt: new Date().toISOString(), truncated: isCut, events: [{ id: `e-${team}`, at: new Date().toISOString(), kind: 'itemAdded', ref: `${team}#1`, title: team }] })
  })
  const wrapper = ({ children }: { children: ReactNode }) => <TabProviders client={client}>{children}</TabProviders>
  return { asked, wrapper }
}

describe('the events of a team', () => {
  it('asks for the last six hours', async () => {
    const { asked, wrapper } = node()
    const { result } = renderHook(() => useTeamEvents('acme', 'app'), { wrapper })
    await waitFor(() => expect(result.current.status).toBe('complete'))
    const since = Date.parse(asked[0]?.searchParams.get('since') ?? '')
    const six = EVENTS_HOURS * 3_600_000
    expect(Date.now() - since).toBeGreaterThan(six - 60_000)
    expect(Date.now() - since).toBeLessThan(six + 60_000)
  })

  it('is read for each team apart in one app: another team’s events are not this one’s', async () => {
    const { wrapper } = node()
    const { result } = renderHook(() => ({ app: useTeamEvents('acme', 'app'), site: useTeamEvents('acme', 'site') }), { wrapper })
    await waitFor(() => expect(result.current.app.status).toBe('complete'))
    await waitFor(() => expect(result.current.site.status).toBe('complete'))
    expect(result.current.app).toMatchObject({ value: [{ id: 'e-app' }] })
    expect(result.current.site).toMatchObject({ value: [{ id: 'e-site' }] })
  })

  it('names what a cut answer lacks: the newest events', async () => {
    const { wrapper } = node(true)
    const { result } = renderHook(() => useTeamEvents('acme', 'app'), { wrapper })
    await waitFor(() => expect(result.current.status).toBe('partial'))
    expect(result.current).toMatchObject({ missing: [NEWEST_EVENTS] })
    expect(NEWEST_EVENTS).toStrictEqual({ part: 'the newest events', state: 'partial' })
  })
})
