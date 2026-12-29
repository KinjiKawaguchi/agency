import { screen, waitFor } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import { renderApp, currentQueryClient } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'

beforeAll(() => warmUnitPages())

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

describe('the tasks an agent holds, when the teams that name it are not all read', () => {
  it.each([403, 404])('hides the section when tickets answer %s', async (status) => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true, tickets: true })
    const client = createApiClient(request => new URL(request.url).pathname.endsWith('/tickets') ? Promise.resolve(json({ error: 'Refused' }, status)) : node.handle(request))
    renderApp({ path: '/org/acme/app?person=app-lead', node, client, enrolled: true })
    await screen.findByText('Where they are')
    await waitFor(() => expect(currentQueryClient().getQueryState(['tickets', 'acme'])?.status).toBe('error'))
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Tasks they hold' })).not.toBeInTheDocument())
  })

  it('does not claim no team names the agent when the team views fail, and names the teams it could not read', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true, tickets: true })
    const client = createApiClient(request => /\/teams\/[^/]+\/view$/.test(new URL(request.url).pathname) ? Promise.resolve(json({ error: 'The board is unavailable.' }, 503)) : node.handle(request))
    renderApp({ path: '/org/acme/app?person=app-lead', node, client, enrolled: true })
    // The region is the bar of the loading code first and another element once drawn: it is asked for again at each try.
    await waitFor(() => expect(screen.getByRole('region', { name: 'Tasks they hold' })).toHaveTextContent('could not be read, so what they hold there is not known.'))
    const section = screen.getByRole('region', { name: 'Tasks they hold' })
    expect(section.querySelector('.skeleton')).toBeNull()
    expect(section).not.toHaveTextContent('Their tasks cannot be found, because no team names them.')
  })
})

it('lists what the teams that were read give and names the team whose view could not be read, which may name the agent too', async () => {
  const node = createTestNode({ chart: 'sample', activity: true, conversations: true, tickets: true })
  const client = createApiClient(async request => {
    const path = new URL(request.url).pathname
    if (path === '/api/orgs/acme/teams/site/view') return json({ error: 'The board is unavailable.' }, 503)
    const answer = await node.handle(request)
    if (path === '/api/orgs/acme/teams/app/view') return json({ ...await answer.json(), agentParties: [{ name: 'lead', id: 'app-lead' }] })
    return answer
  })
  renderApp({ path: '/org/acme/app?person=app-lead', node, client, enrolled: true })
  await screen.findByRole('region', { name: 'Tasks they hold' })
  await waitFor(() => expect(screen.getByRole('region', { name: 'Tasks they hold' })).toHaveTextContent('could not be read, so what they hold there is not known.'), { timeout: 8000 })
  // Nothing listed is not said as "no tasks" while a team that may name them is unread.
  expect(screen.getByRole('region', { name: 'Tasks they hold' })).toHaveTextContent('Site could not be read')
  expect(screen.getByRole('region', { name: 'Tasks they hold' })).not.toHaveTextContent('No tasks in progress, waiting for release or next.')
  // No number stands beside the heading: it would count only the teams that were read.
  expect(screen.getByRole('region', { name: 'Tasks they hold' }).querySelector('.count')).toBeNull()
})

// The org's teams are `app` and `site`: `site` is the one still read.
it('draws a bar, and neither a list nor an empty line, while another team that may name the agent is still read', async () => {
  const node = createTestNode({ chart: 'sample', activity: true, conversations: true, tickets: true })
  const client = createApiClient(async request => {
    const path = new URL(request.url).pathname
    if (path === '/api/orgs/acme/teams/site/view') return new Promise<Response>(() => undefined)
    const answer = await node.handle(request)
    if (path === '/api/orgs/acme/teams/app/view') return json({ ...await answer.json(), agentParties: [{ name: 'lead', id: 'app-lead' }] })
    if (path === '/api/orgs/acme/tickets') {
      const body = await answer.json()
      return json({ ...body, teams: [{ ...body.teams[0], team: 'app', epics: [], withoutEpic: [] }, { ...body.teams[0], team: 'site', epics: [], withoutEpic: [{ ...body.teams[0].withoutEpic[0], assignee: 'chief', status: 'next' }] }] })
    }
    return answer
  })
  renderApp({ path: '/org/acme/app?person=app-lead', node, client, enrolled: true })
  await screen.findByRole('region', { name: 'Tasks they hold' })
  // The team that has answered names the agent and the other is pending: the section waits for it, as a bar under the heading's words. The bar that stands in while the
  // section's code loads is the same region, so the wait is long enough for the code to be loaded, and the section is taken again after it.
  await new Promise((resolve) => setTimeout(resolve, 2000))
  const section = screen.getByRole('region', { name: 'Tasks they hold' })
  expect(section.querySelector('.skeleton')).not.toBeNull()
  expect(section).not.toHaveTextContent('No tasks in progress, waiting for release or next.')
  expect(section.querySelector('.count')).toBeNull()
})
