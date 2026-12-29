import listSample from '../../../../../../testdata/conversation-list.sample.json' with { type: 'json' }
import ticketsSample from '../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { openComments } from '@/test/inboxMenus'
import { playPopovers } from '@/test/popovers'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox, warmTalkPages } from '@/test/warmPages'

beforeAll(async () => {
  await Promise.all([warmInbox(), warmTalkPages(), import('./OpenCard')])
})
beforeEach(() => playPopovers())

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const CHART = '/api/orgs/acme/chart'
const TICKETS = '/api/orgs/acme/tickets'
const VIEW = '/api/orgs/acme/teams/app/view'
/** The team calls the agent `lead`, and the node says which member of the org that is. The tasks are given to that name. */
const agents = listSample.agents.map((agent) => (agent.talkWith === 'lead' ? { ...agent, orgAgent: 'app-lead' } : agent))
const tickets = {
  ...ticketsSample,
  teams: ticketsSample.teams.map((team) => ({
    ...team,
    epics: team.epics.map((epic) => ({ ...epic, children: epic.children.map((child) => ({ ...child, assignee: 'lead' })) })),
    withoutEpic: team.withoutEpic.map((one) => ({ ...one, assignee: 'lead' })),
  })),
}

/** An app over a node of which some answers are replaced, and what it was asked for. */
function show(path: string, answers: Readonly<Record<string, () => Response>> = {}) {
  const node = createTestNode({ conversations: true, chart: 'sample', tickets: true })
  const asked: string[] = []
  const client = createApiClient(async (request) => {
    const { pathname } = new URL(request.url, 'http://mock.local')
    asked.push(pathname)
    const answer = answers[pathname]
    if (answer !== undefined) return answer()
    if (pathname === '/api/conversations') return json({ ...listSample, agents })
    if (pathname === TICKETS) return json(tickets)
    if (pathname !== VIEW) return node.handle(request)
    const snapshot = (await (await node.handle(request)).json()) as { view: { people: ReadonlyArray<{ id: string }> } }
    const { view } = snapshot
    // What a message to the agent names, by which the heading of a conversation finds them in the team.
    const people = view.people.map((one) => (one.id === 'lead' ? { ...one, talkWith: 'lead' } : one))
    return json({ ...snapshot, view: { ...view, people }, agentParties: [{ name: 'lead', id: 'app-lead' }, { name: 'backend', id: 'dev-lead' }] })
  })
  return { ...renderApp({ path, node, client, enrolled: true }), asked }
}

const rest = (on: Element) => fireEvent.pointerEnter(on, { pointerType: 'mouse' })
const restOnLead = async () => rest(within(await screen.findByRole('link', { name: 'Open the conversation with Lead' })).getByText('Lead'))
const cardOf = async (name: string) => within(await screen.findByRole('dialog', { name }))

describe('the card of an agent', () => {
  it('is read only once it is open, and says what they do, where they are and what they hold', async () => {
    const { asked } = show('/talk')
    await screen.findByRole('link', { name: 'Open the conversation with Lead' })
    expect(asked).not.toContain(TICKETS)
    await restOnLead()
    const card = await cardOf('Lead')
    // The mark of the face says the same word for a screen reader.
    expect(await card.findByText('Working', { selector: 'em' })).toBeInTheDocument()
    const place = await card.findByRole('list', { name: 'Place in the organization' })
    expect(within(place).getAllByRole('listitem').map((row) => row.textContent)).toEqual(['Acme', expect.stringContaining('Product'), expect.stringContaining('Development'), expect.stringContaining('App'), expect.stringMatching(/App lead.*Head/)])
    // Done tasks and the backlog are not held.
    const tasks = (await card.findByRole('heading', { name: /Assigned tasks/ })).closest('section') as HTMLElement
    expect(within(tasks).getAllByRole('listitem')).toHaveLength(2)
    expect(within(tasks).getByRole('heading', { name: /Assigned tasks/ })).toHaveTextContent('2')
    expect(card.getByRole('link', { name: 'Talk' })).toHaveAttribute('href', '/talk/acme/app/lead')
    expect(card.getByRole('link', { name: 'See in the org' })).toHaveAttribute('href', '/org/acme/app?person=app-lead')
    expect(card.queryByRole('status')).not.toBeInTheDocument()
    expect(asked).toContain(TICKETS)
  })

  it('has no way to the conversation that is open', async () => {
    show('/talk/acme/app/lead')
    await userEvent.click(await screen.findByRole('button', { name: 'Lead' }))
    const card = await cardOf('Lead')
    expect(await card.findByRole('link', { name: 'See in the org' })).toBeInTheDocument()
    expect(card.queryByRole('link', { name: 'Talk' })).not.toBeInTheDocument()
  })

  it.each([403, 404])('leaves out what the node refuses with %i, and says nothing of a failure', async (status) => {
    show('/talk', { [TICKETS]: () => json({ error: 'no' }, status), [CHART]: () => json({ error: 'no' }, status) })
    await restOnLead()
    const card = await cardOf('Lead')
    expect(await card.findByText('App')).toBeInTheDocument()
    await waitFor(() => expect(card.queryByRole('status')).not.toBeInTheDocument())
    expect(card.queryByRole('alert')).not.toBeInTheDocument()
    expect(card.queryByRole('heading')).not.toBeInTheDocument()
    expect(card.queryByRole('list')).not.toBeInTheDocument()
    expect(card.queryByRole('link', { name: 'See in the org' })).not.toBeInTheDocument()
  })

  it('says that something could not be read, and reads it again at a press', async () => {
    let isDown = true
    show('/talk', { [TICKETS]: () => (isDown ? json({ error: 'down' }, 500) : json(tickets)) })
    await restOnLead()
    const card = await cardOf('Lead')
    expect(await card.findByRole('alert')).toHaveTextContent('Could not be read')
    expect(card.queryByRole('heading', { name: /Assigned tasks/ })).not.toBeInTheDocument()
    // What was read stands.
    expect(card.getByRole('list', { name: 'Place in the organization' })).toBeInTheDocument()
    isDown = false
    fireEvent.click(card.getByRole('button', { name: 'Read again' }))
    expect(await card.findByRole('heading', { name: /Assigned tasks/ })).toBeInTheDocument()
    expect(card.queryByRole('alert')).not.toBeInTheDocument()
  })
})

describe('the card in the inbox', () => {
  const TITLE = 'Which database should the app use in production?'

  it('names the request that waits for the viewer’s answer, with the way to it', async () => {
    show('/desk')
    const row = await screen.findByRole('option', { name: /Which database should the app use/ })
    rest(row.querySelector('.participant-name') as Element)
    const card = await cardOf('Backend')
    expect(await card.findByText(/^Waiting for your reply/)).toBeInTheDocument()
    expect(card.getByText(TITLE)).toBeInTheDocument()
    expect(decodeURIComponent(card.getByRole('link', { name: 'Reply' }).getAttribute('href') ?? '')).toContain('acme:app:r-20261124-110000-a1b2')
  })

  it('opens at a press on who raised the open request and on who wrote a post', async () => {
    show('/desk?item=acme:app:r-20261124-110000-a1b2')
    await openComments()
    const names = await within(screen.getByRole('article')).findAllByRole('button', { name: 'Backend' })
    // The head and the reply.
    expect(names).toHaveLength(2)
    await userEvent.click(names[1] as HTMLElement)
    const card = await cardOf('Backend')
    expect(await card.findByText(TITLE)).toBeInTheDocument()
    // It is the one that is open.
    expect(card.queryByRole('link', { name: 'Reply' })).not.toBeInTheDocument()
  })

  it('is on no name of what is no one on the team', async () => {
    show('/desk')
    const row = await screen.findByRole('option', { name: /Drop support for the old export format/ })
    rest(row.querySelector('.participant-name') as Element)
    await new Promise((resolve) => setTimeout(resolve, 500))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })
})
