import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../../../api/client'
import type { ChartUnit, OrgChart } from '../../../api/clientApi'
import { renderApp } from '../../../test/render'
import { createTestNode } from '../../../test/testDevice'
import { teamBudget } from '../../../test/unitBudget'

const unit = (id: string, label: string, parent?: string, hasTeam = true): ChartUnit => ({
  id, label, holds: { people: 1, agents: 2 }, ...(parent === undefined ? {} : { parent }), ...(hasTeam ? { team: { node: 'https://alice.example' } } : {}),
})
/** The units `app` and `site` are the mock node's two teams; `remote` is a team under the same unit that this node does not give the viewer; `elsewhere` is a unit of another part of the org. */
const chart: OrgChart = {
  org: 'acme', label: 'Sample org', version: 1, shape: 2, members: [],
  units: [unit('product', 'Product', undefined, false), unit('app', 'App', 'product'), unit('site', 'Site', 'product'), unit('remote', 'Remote', 'product'), unit('elsewhere', 'Elsewhere', undefined)],
}

function open(path: string, options: { usage?: boolean; usageFailsWith?: number; usageFor?: (team: string) => Response | undefined; teamPending?: boolean } = {}) {
  const { usageFor, teamPending, ...nodeOptions } = options
  const node = createTestNode({ chart: 'sample', ...nodeOptions })
  const client = createApiClient(async (request) => {
    const url = new URL(request.url).pathname
    const asked = /^\/api\/orgs\/acme\/teams\/([^/]+)\/usage$/.exec(url)
    const own = asked === null ? undefined : usageFor?.(asked[1] ?? '')
    if (own !== undefined) return own
    if (teamPending === true && url === '/api/orgs/acme/teams/app/view') return new Promise<Response>(() => undefined)
    if (url === '/api/orgs/acme/chart') return Response.json(chart)
    if (url.endsWith('/budget')) return Response.json(teamBudget(10))
    const answer = await node.handle(request)
    if (url !== '/api/about') return answer
    const about = await answer.json()
    return Response.json({ ...about, capabilities: [...about.capabilities, 'budget'] })
  })
  return renderApp({ path, node, client, enrolled: true, ...nodeOptions })
}

const section_ = (scope: ReturnType<typeof within>): HTMLElement => scope.getByRole('heading', { level: 3 }).closest('section') as HTMLElement
const section = async (name: string) => within((await screen.findByRole('heading', { level: 3, name })).closest('section') as HTMLElement)

describe('token use in a unit’s budget tab', () => {
  it('draws one section for each team of the unit and of the units under it, and none for a team elsewhere', async () => {
    open('/org/acme/product?tab=budget', { usage: true })
    expect(await screen.findByRole('heading', { level: 3, name: 'App team tokens' })).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 3, name: 'Site team tokens' })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: /Elsewhere|Remote/ })).not.toBeInTheDocument()
  })

  it('draws only the unit’s own team when it has none beneath it', async () => {
    open('/org/acme/app?tab=budget', { usage: true })
    expect(await screen.findByRole('heading', { level: 3, name: 'App team tokens' })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Site team tokens' })).not.toBeInTheDocument()
  })

  it('shows the report as the costs page did: the tiles, the cost by day and a table by person', async () => {
    open('/org/acme/app?tab=budget', { usage: true })
    const app = await section('App team tokens')
    expect(await app.findByRole('table')).toBeInTheDocument()
    expect(app.getAllByRole('rowheader').map((cell) => cell.textContent).toSorted()).toEqual(['Backend', 'Docs', 'Frontend', 'Lead'])
    expect(app.getByRole('group', { name: 'Cost by day' }).querySelectorAll('.column')).toHaveLength(14)
    expect(app.getByText(/Priced as if billed by the API/)).toBeInTheDocument()
  })

  it('redraws for a longer period, in every team’s section', async () => {
    const user = userEvent.setup()
    open('/org/acme/product?tab=budget', { usage: true })
    const app = await section('App team tokens')
    await user.click((await app.findAllByRole('button', { name: '30 days' }))[0] as HTMLElement)
    await waitFor(() => expect(app.getByRole('group', { name: 'Cost by day' }).querySelectorAll('.column')).toHaveLength(30))
    const site = await section('Site team tokens')
    await waitFor(() => expect(site.getByRole('group', { name: 'Cost by day' }).querySelectorAll('.column')).toHaveLength(30))
  })

  it('says a team does not report token use when its node answers 404', async () => {
    open('/org/acme/app?tab=budget')
    const app = await section('App team tokens')
    expect(await app.findByText('This team does not report token usage.')).toBeInTheDocument()
    expect(app.queryByRole('table')).not.toBeInTheDocument()
  })

  it('says the team could not answer when it fails with 503', async () => {
    open('/org/acme/app?tab=budget', { usageFailsWith: 503 })
    const app = await section('App team tokens')
    expect(await app.findByRole('alert')).toHaveTextContent('The team could not report its token usage right now')
  })

  it('draws no section, and no error, for a team whose usage the node refuses to this viewer (403)', async () => {
    open('/org/acme/app?tab=budget', { usageFailsWith: 403 })
    await screen.findByRole('heading', { name: 'This week’s budget and spend' })
    await waitFor(() => expect(document.querySelector('.budget-section .skeleton')).toBeNull())
    expect(screen.queryByRole('heading', { name: 'App team tokens' })).not.toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('draws no number for a team’s tokens while its report is read', async () => {
    const node = createTestNode({ chart: 'sample', usage: true })
    const client = createApiClient(async (request) => {
      const url = new URL(request.url).pathname
      if (url === '/api/orgs/acme/chart') return Response.json(chart)
      if (url.endsWith('/budget')) return Response.json(teamBudget(10))
      if (url.endsWith('/usage')) return new Promise<Response>(() => undefined)
      const answer = await node.handle(request)
      if (url !== '/api/about') return answer
      const about = await answer.json()
      return Response.json({ ...about, capabilities: [...about.capabilities, 'budget'] })
    })
    renderApp({ path: '/org/acme/app?tab=budget', node, client, enrolled: true })
    const app = await section('App team tokens')
    expect(app.queryByRole('table')).not.toBeInTheDocument()
    expect(app.getByRole('group', { name: 'Period' })).toBeInTheDocument()
    expect(section_(app).querySelectorAll('.skeleton').length).toBeGreaterThan(0)
    expect(app.queryByText(/\$0/)).not.toBeInTheDocument()
  })

  it('shows only the teams that answer when another is refused, with no row, mark or word for the refused one and no figure for the whole', async () => {
    open('/org/acme/product?tab=budget', { usage: true, usageFor: (team) => (team === 'site' ? Response.json({ error: 'Not for this viewer.' }, { status: 403 }) : undefined) })
    const app = await section('App team tokens')
    expect(await app.findByRole('table')).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: /Site/ })).not.toBeInTheDocument()
    expect(screen.queryByText(/not let|refused|did not give|2 teams|1 team/i)).not.toBeInTheDocument()
    expect(screen.getAllByRole('table')).toHaveLength(1)
  })

  it('keeps a failed read as a line in its own team’s section, with a button that reads it again', async () => {
    const user = userEvent.setup()
    let isDown = true
    open('/org/acme/product?tab=budget', { usage: true, usageFor: (team) => (team === 'site' && isDown ? Response.json({ error: 'Down.' }, { status: 503 }) : undefined) })
    const site = await section('Site team tokens')
    expect(await site.findByRole('alert')).toHaveTextContent('could not report its token usage right now')
    expect((await section('App team tokens')).queryByRole('alert')).not.toBeInTheDocument()
    isDown = false
    await user.click(site.getByRole('button', { name: 'Read again' }))
    expect(await site.findByRole('table')).toBeInTheDocument()
  })

  it('keeps to bars until the team’s people are read, so that the series are not drawn under ids and then renamed', async () => {
    open('/org/acme/app?tab=budget', { usage: true, usageFor: undefined, teamPending: true })
    const app = await section('App team tokens')
    expect(app.getByRole('group', { name: 'Period' })).toBeInTheDocument()
    await waitFor(() => expect(section_(app).querySelectorAll('.skeleton').length).toBeGreaterThan(0))
    expect(app.queryByRole('table')).not.toBeInTheDocument()
  })
})
