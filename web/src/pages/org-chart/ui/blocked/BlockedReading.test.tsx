import { act, waitFor, within } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import type { OrgChart } from '@/api/clientApi'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'

beforeAll(() => warmUnitPages(['tasks']))

type ChartUnit = OrgChart['units'][number]
const unit = (id: string, parent?: string, team = false): ChartUnit => ({ id, label: `Unit ${id}`, ...(parent === undefined ? {} : { parent }), ...(team ? { team: { node: 'https://alice.example' } } : {}), holds: { people: 0, agents: 0 } })
const CHART: OrgChart = { org: 'acme', label: 'Acme', version: 1, shape: 2, units: [unit('dev'), unit('app', 'dev', true), unit('site', 'dev', true)], members: [] }

/** The page of the unit dev, which runs the teams app and site. Neither has anything blocked, and those in `held` answer only once let go. */
function openDev(held: readonly string[]) {
  const node = createTestNode({ chart: 'sample', tickets: true })
  const releases: Array<() => void> = []
  const answered = new Set<string>()
  const client = createApiClient(async (request) => {
    const path = new URL(request.url).pathname
    if (path === '/api/orgs/acme/chart') return Response.json(CHART)
    const team = /^\/api\/orgs\/acme\/teams\/([^/]+)\/view$/.exec(path)?.[1]
    if (team === undefined) return node.handle(request)
    if (held.includes(team)) await new Promise<void>((release) => releases.push(release))
    const body = (await (await node.handle(request)).json()) as { view: { work: Array<{ blocked?: unknown }> } }
    answered.add(team)
    return Response.json({ ...body, view: { ...body.view, work: body.view.work.map(({ blocked: _, ...item }) => item) } })
  })
  renderApp({ path: '/org/acme/dev', node, client, enrolled: true })
  return { answered, releases }
}

const reading = () => document.querySelector<HTMLElement>('.unit-head .unit-blocked-reading')

describe('the blocked work of a unit while a team has not answered', () => {
  it.each([
    ['every team is', ['app', 'site']],
    ['one team is, beside one read with nothing blocked,', ['site']],
  ])('is said to be read in the unit’s name line while %s being read, and no longer once read', async (_, held) => {
    const { answered, releases } = openDev(held)
    await waitFor(() => expect(releases.length).toBeGreaterThanOrEqual(held.length))
    await waitFor(() => expect(answered.size).toBe(2 - held.length))
    await waitFor(() => expect(reading()).not.toBeNull())
    expect(within(reading() as HTMLElement).getByRole('status')).toHaveTextContent('Blocked work')
    await act(async () => releases.splice(0).forEach((release) => release()))
    await waitFor(() => expect(reading()).toBeNull())
  })
})
