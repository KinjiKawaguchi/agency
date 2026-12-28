import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { membersOf, WAITING_CLAIM } from '@/mock/features/members'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

afterEach(() => window.localStorage.clear())

it('narrows who waits by the orgs chosen, with the members’ own filter and choice, while the menu counts everyone', async () => {
  const inLab = { ...WAITING_CLAIM, id: 'lab.eve', org: 'lab', seat: 'eve', seatLabel: 'Eve (sales)' }
  const node = createTestNode({ members: true, claims: 'waiting', moreOrgs: true })
  const client = createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    if (path === '/api/claims') return Response.json({ claims: [WAITING_CLAIM, inLab] })
    const org = /^\/api\/orgs\/(lab|club)\/members$/.exec(path)?.[1]
    return org === undefined ? node.handle(request) : Response.json({ ...membersOf('acme'), org })
  })
  renderApp({ path: '/org?page=approvals', node, client, enrolled: true })
  const cards = () => screen.queryAllByRole('listitem', { name: /^(Dan|Eve) \(/ }).map((one) => one.getAttribute('aria-label'))
  const chip = (name: string) => within(screen.getByRole('group', { name: 'Organization' })).getByRole('button', { name })
  await waitFor(() => expect(cards()).toEqual(['Dan (finance)', 'Eve (sales)']))

  await userEvent.click(chip('Lab'))
  expect(cards()).toEqual(['Eve (sales)'])
  expect(screen.getByRole('link', { name: /^Join approvals.*2 waiting$/ })).toBeInTheDocument()

  await userEvent.click(screen.getByRole('link', { name: 'Members' }))
  await screen.findByRole('heading', { level: 2, name: 'Members' })
  await waitFor(() => expect(chip('Lab')).toHaveAttribute('aria-pressed', 'true'))
  await userEvent.click(chip('Club'))
  await userEvent.click(chip('Lab'))

  // No one waits in the org that is chosen: the filter stays, and is the way to the others.
  await userEvent.click(screen.getByRole('link', { name: /^Join approvals/ }))
  await screen.findByRole('heading', { level: 2, name: 'Join approvals' })
  await waitFor(() => expect(chip('Club')).toHaveAttribute('aria-pressed', 'true'))
  expect(cards()).toEqual([])
  await userEvent.click(chip('Club'))
  await waitFor(() => expect(cards()).toEqual(['Dan (finance)', 'Eve (sales)']))
})
