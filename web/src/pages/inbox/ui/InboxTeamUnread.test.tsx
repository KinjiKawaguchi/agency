import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

const PROPOSAL = 'Add a second frontend agent'
const LIST_FAILED = 'Requests could not be read'
const TEAM_FAILED = /^Could not load this team: /

/** A node whose views of the teams matched by `fails` answer 503 (no replica) at every read while `isDown()` says so; the other teams answer. */
function teamsDown(fails: RegExp, isDown: () => boolean = () => true) {
  const node = createTestNode()
  const client = createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    if (/\/teams\/[^/]+\/view$/.test(path) && fails.test(path) && isDown()) {
      return new Response(JSON.stringify({ error: 'The node has no replica of this team yet.' }), { status: 503, headers: { 'content-type': 'application/json' } })
    }
    return node.handle(request)
  })
  return { node, client }
}

/** The waits of the page between tries of a failed read, short enough for a test. */
const QUICK = [5, 5, 5, 5, 5]

const teamLine = (name: string) => screen.getByText(name, { selector: '.inbox-unread-team b' }).closest('.inbox-unread-team') as HTMLElement

describe('the inbox with a team the node cannot read', () => {
  it('lists the requests of the teams it read, and says by name the one it could not, in its place and not as the failure of the list', async () => {
    const { node, client } = teamsDown(/\/teams\/site\/view$/)
    renderApp({ path: '/desk', node, client, enrolled: true, retryDelays: QUICK })
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    const line = await waitFor(() => teamLine('Site'))
    expect(within(line).getByText(TEAM_FAILED)).toBeInTheDocument()
    expect(within(line).getByRole('button', { name: 'Try again' })).toBeInTheDocument()
    expect(screen.queryByText(LIST_FAILED)).not.toBeInTheDocument()
    expect(document.querySelectorAll('.inbox-unread-team')).toHaveLength(1)
  })

  it('still says a team it could not read when the filters chose another team', async () => {
    const { node, client } = teamsDown(/\/teams\/site\/view$/)
    const user = userEvent.setup()
    renderApp({ path: '/desk', node, client, enrolled: true, retryDelays: QUICK })
    await screen.findByRole('option', { name: new RegExp(PROPOSAL) })
    await user.click(screen.getByRole('button', { name: 'Search and narrow' }))
    await user.click(screen.getByRole('button', { name: 'Filter' }))
    await user.click(within(screen.getByRole('group', { name: 'Organizations and teams (any number)' })).getByRole('button', { name: 'App' }))
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    const line = await waitFor(() => teamLine('Site'))
    expect(within(line).getByText(TEAM_FAILED)).toBeInTheDocument()
  })

  it('counts what matches of the teams it read, without a total that would claim to be of all of them', async () => {
    const { node, client } = teamsDown(/\/teams\/site\/view$/)
    const user = userEvent.setup()
    renderApp({ path: '/desk', node, client, enrolled: true, retryDelays: QUICK })
    await screen.findByRole('option', { name: new RegExp(PROPOSAL) })
    await waitFor(() => teamLine('Site'))
    await user.click(screen.getByRole('button', { name: 'Search and narrow' }))
    await user.type(screen.getByRole('searchbox', { name: 'Search requests' }), 'frontend')
    expect(document.querySelector('.inbox-results')).toHaveTextContent('1 request matches.')
  })

  it('does not say that nothing waits while a team could not be read', async () => {
    const { node, client } = teamsDown(/\/teams\/app\/view$/)
    renderApp({ path: '/desk', node, client, enrolled: true, retryDelays: QUICK })
    await waitFor(() => teamLine('App'))
    expect(screen.queryByText('No requests')).not.toBeInTheDocument()
    expect(screen.queryByText(LIST_FAILED)).not.toBeInTheDocument()
  })

  it('reads the team again from its own button, and lists its requests once it answers', async () => {
    let isDown = true
    const { node, client } = teamsDown(/\/teams\/app\/view$/, () => isDown)
    const user = userEvent.setup()
    renderApp({ path: '/desk', node, client, enrolled: true, retryDelays: QUICK })
    const line = await waitFor(() => teamLine('App'))
    expect(screen.queryByRole('option', { name: new RegExp(PROPOSAL) })).not.toBeInTheDocument()
    isDown = false
    await user.click(within(line).getByRole('button', { name: 'Try again' }))
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    // Once every team is read, nothing of the failure is left, not even an empty band above the list.
    await waitFor(() => expect(document.querySelector('.inbox-unread-teams')).toBeNull())
  })

  it('says the list could not be read, once, when no team could be read', async () => {
    const { node, client } = teamsDown(/./)
    renderApp({ path: '/desk', node, client, enrolled: true, retryDelays: QUICK })
    // The list is drawn once every read has ended (before, its skeleton shows a button to search that is turned off): it is there that the failure must be said.
    await waitFor(() => expect(screen.getByRole('button', { name: 'Search and narrow' })).toBeEnabled())
    expect(screen.getAllByText(LIST_FAILED)).toHaveLength(1)
    expect(document.querySelector('.inbox-unread-team')).toBeNull()
    expect(screen.queryByText('No requests')).not.toBeInTheDocument()
  })
})
