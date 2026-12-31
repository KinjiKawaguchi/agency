import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import type { TeamSnapshot } from '@/api/clientApi'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { withRequestFor } from '@/test/views'
import { warmInbox, warmUnitPages } from '@/test/warmPages'

beforeAll(() => Promise.all([warmUnitPages(), warmInbox()]))

it('opens matching requests across the org, keeps other orgs separate and signs for the request’s own team', async () => {
  const user = userEvent.setup()
  const sample = withRequestFor('owner')
  const source = { ...sample.requests.at(-1)!, title: 'Include the archive?', issue: 'app#12' }
  const view = { ...sample, team: 'backend', requests: [source] }
  const node = createTestNode({ chart: 'sample', tickets: true, moreOrgs: true, view })
  const otherRead = vi.fn()
  const client = createApiClient(async (request) => {
    const { pathname } = new URL(request.url)
    const answer = await node.handle(request)
    if (pathname !== '/api/orgs/lab/teams/research/view') return answer
    const snapshot: TeamSnapshot = await answer.json()
    otherRead()
    const item = { ...source, title: 'A different organization' }
    return Response.json({ ...snapshot, view: { ...snapshot.view, requests: [item] }, mine: [item.id] })
  })
  renderApp({ path: '/org/acme/app?tab=tasks&task=app%2Fapp%2312&heldBy=app-lead', node, client, enrolled: true, confirmBefore: false })
  await waitFor(() => expect(otherRead).toHaveBeenCalled())
  await waitFor(() => expect(document.querySelector('.ut-detail')).toBeInTheDocument())
  const detail = within(document.querySelector<HTMLElement>('.ut-detail')!)
  const link = await detail.findByRole('link', { name: /Include the archive/ })
  expect(decodeURIComponent(link.getAttribute('href') ?? '')).toContain('request=acme:backend:' + source.id)
  expect(detail.queryByRole('link', { name: /A different organization/ })).toBeNull()
  await user.click(link)
  const panel = within(await screen.findByRole('complementary', { name: 'Include the archive?' }))
  await user.click(await panel.findByRole('checkbox', { name: /Include them/ }))
  await user.click(panel.getByRole('button', { name: /Reply with/ }))
  await waitFor(() => expect(node.decisions()).toHaveLength(1))
  expect(node.decisions()[0]).toMatchObject({ org: 'acme', team: 'backend', choice: 'yes' })
})
