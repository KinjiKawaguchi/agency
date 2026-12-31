import listSample from '../../../../../../testdata/conversation-list.sample.json' with { type: 'json' }
import chartSample from '../../../../../../testdata/orgchart.sample.json' with { type: 'json' }
import ticketsSample from '../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { openComments } from '@/test/inboxMenus'
import { playPopovers } from '@/test/popovers'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox, warmTalkPages, warmUnitPages } from '@/test/warmPages'

beforeAll(async () => {
  await Promise.all([warmInbox(), warmTalkPages(), warmUnitPages(['tasks']), import('./OpenCard')])
})
beforeEach(() => playPopovers())

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const CHART = '/api/orgs/acme/chart'
const TICKETS = '/api/orgs/acme/tickets'
const VIEW = '/api/orgs/acme/teams/app/view'
const PLAN = '/api/orgs/acme/teams/app/timelines'
const step = (id: string, state: string) => ({ id, title: `Step ${id}`, state, isWithheld: false, changedAt: '2026-11-24T11:00:00Z', isUnchanged: false, spans: state === 'todo' ? [] : [{ state: 'doing', from: '2026-11-24T10:00:00Z', ...(state === 'done' ? { to: '2026-11-24T10:05:00Z' } : {}) }], steps: [] })
const planOf = (steps: readonly object[], requests: readonly object[] = [], runs: readonly object[] = []) => () =>
  json({ org: 'acme', team: 'app', generatedAt: '2026-11-24T12:00:00Z', since: '2026-11-23T12:00:00Z', agents: [{ name: 'lead', steps, runs, requests, isUnreadable: false }] })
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
function show(path: string, answers: Readonly<Record<string, () => Response | Promise<Response>>> = {}) {
  const node = createTestNode({ conversations: true, chart: 'sample', tickets: true, members: true, history: 3 })
  const asked: string[] = []
  const client = createApiClient(async (request) => {
    const { pathname } = new URL(request.url, 'http://mock.local')
    asked.push(pathname)
    const answer = answers[pathname]
    if (answer !== undefined) return answer()
    if (pathname === '/api/conversations') return json({ ...listSample, agents })
    if (pathname === TICKETS) return json(tickets)
    if (pathname !== VIEW) return node.handle(request)
    const snapshot = (await (await node.handle(request)).json()) as { view: { people: ReadonlyArray<{ id: string; kind: string }>; work: ReadonlyArray<{ ref: string }> } }
    const { view } = snapshot
    // What a message to the agent names, by which the heading of a conversation finds them in the team.
    const people = view.people.map((one) => (one.id === 'lead' ? { ...one, talkWith: 'lead' } : one))
    // A person of the org on the team, by a name that is only the team's.
    const alice = people.filter(({ id }) => id === 'lead').map((one) => ({ ...one, id: 'al', label: 'Al', kind: 'human', state: 'working', talkWith: undefined }))
    // One at work, under two that it is a part of, and one that waits for release.
    const work = view.work.map((one) => (['app#11', 'app#12'].includes(one.ref) ? { ...one, assignee: 'lead' } : one))
    return json({ ...snapshot, view: { ...view, work, people: [...people, ...alice] }, personParties: [{ name: 'al', id: 'alice' }], agentParties: [{ name: 'lead', id: 'app-lead' }, { name: 'backend', id: 'dev-lead' }] })
  })
  return { ...renderApp({ path, node, client, enrolled: true }), asked }
}

const rest = (on: Element) => fireEvent.pointerEnter(on, { pointerType: 'mouse' })
const restOnLead = async () => rest(within(await screen.findByRole('link', { name: 'Open the conversation with Lead' })).getByText('Lead'))
const cardOf = async (name: string) => within(await screen.findByRole('dialog', { name }))

describe('the card of an agent', () => {
  it('says what they do, where they are and what they have on hand, with what that is a part of, and reads none of the owner’s tasks for it', async () => {
    const { asked } = show('/talk')
    await restOnLead()
    const card = await cardOf('Lead')
    // The mark of the face says the same word for a screen reader.
    expect(await card.findByText('Working', { selector: 'em' })).toBeInTheDocument()
    const place = await card.findByRole('list', { name: 'Place in the organization' })
    expect(within(place).getAllByRole('listitem').map((row) => row.textContent)).toEqual(['Acme', expect.stringContaining('Product'), expect.stringContaining('Development'), expect.stringContaining('App'), expect.stringMatching(/App lead.*Head/)])
    const tasks = (await card.findByRole('heading', { name: /Assigned tasks/ })).closest('section') as HTMLElement
    expect(within(tasks).getAllByRole('button').map((row) => row.textContent)).toEqual(['Sign-in and sessions', 'Persistent sessions', 'Store sessions in the database', 'Add a health check endpoint'])
    expect(within(tasks).getByRole('heading', { name: /Assigned tasks/ })).toHaveTextContent('2')
    expect(card.getByRole('link', { name: 'Talk' })).toHaveAttribute('href', '/talk/acme/app/lead')
    expect(card.getByRole('link', { name: 'See in the org' })).toHaveAttribute('href', '/org/acme/app?person=app-lead')
    expect(card.queryByRole('status')).not.toBeInTheDocument()
    expect(asked).not.toContain(TICKETS)
  })

  it('draws what they plan and do, with how much of it is done, and goes when a way in it is taken', async () => {
    const { history } = show('/talk', { [PLAN]: planOf([step('a', 'done'), step('b', 'doing'), step('c', 'todo')], [{ id: 'r-1', step: 'b' }]) })
    await restOnLead()
    const card = await cardOf('Lead')
    const heading = await card.findByRole('heading', { name: /Timeline/ })
    expect(within(heading).getByRole('img')).toHaveTextContent('1/3')
    expect(card.getByText('Step b')).toBeInTheDocument()
    // It stands before the tasks.
    expect(heading.compareDocumentPosition(card.getByRole('heading', { name: /Assigned tasks/ })) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    fireEvent.click(card.getByRole('link', { name: 'Open the request' }))
    await waitFor(() => expect(decodeURIComponent(history.location.href)).toBe('/talk?request=acme:app:r-1'))
    expect(screen.queryByRole('dialog', { name: 'Lead' })).not.toBeInTheDocument()
  })

  it('draws the tasks once the plan that stands above them has answered, so that none moves', async () => {
    let answer: (response: Response) => void = () => undefined
    show('/talk', { [PLAN]: () => new Promise<Response>((resolve) => { answer = resolve }) })
    await restOnLead()
    const card = await cardOf('Lead')
    await card.findByRole('list', { name: 'Place in the organization' })
    expect(card.getByRole('status')).toBeInTheDocument()
    expect(card.queryByRole('heading', { name: /Assigned tasks/ })).not.toBeInTheDocument()
    answer(planOf([step('b', 'doing')])())
    expect(await card.findByRole('heading', { name: /Timeline/ })).toBeInTheDocument()
    expect(card.getByRole('heading', { name: /Assigned tasks/ })).toBeInTheDocument()
  })

  it('says of an agent without a plan that there is none, and nothing where the node gives no plans', async () => {
    const { unmount } = show('/talk', { [PLAN]: planOf([]) })
    await restOnLead()
    expect(await (await cardOf('Lead')).findByText('No steps')).toBeInTheDocument()
    unmount()
    show('/talk', { [PLAN]: () => json({ error: 'no' }, 404) })
    await restOnLead()
    const card = await cardOf('Lead')
    await waitFor(() => expect(card.queryByRole('status')).not.toBeInTheDocument())
    expect(card.queryByText('No steps')).not.toBeInTheDocument()
    expect(card.queryByRole('heading', { name: /Timeline/ })).not.toBeInTheDocument()
  })

  it('lists the background run under way, and folds those that are over; opening them leaves the card open', async () => {
    const runs = [{ id: 'r1', text: 'types', from: '2026-11-24T10:00:00Z', to: '2026-11-24T10:05:00Z' }, { id: 'r2', text: 'tests', from: '2026-11-24T11:50:00Z' }]
    show('/talk', { [PLAN]: planOf([], [], runs) })
    await restOnLead()
    const card = await cardOf('Lead')
    expect(await card.findByRole('button', { name: /^In progress\s*tests\s*10 min$/ })).toBeInTheDocument()
    const row = card.getByRole('button', { name: /1 ended background run$/ })
    await userEvent.click(row)
    expect(row).toHaveAttribute('aria-expanded', 'true')
  })

  it('has no way to the conversation that is open', async () => {
    show('/talk/acme/app/lead')
    await userEvent.click(await screen.findByRole('button', { name: 'Lead' }))
    const card = await cardOf('Lead')
    expect(await card.findByRole('link', { name: 'See in the org' })).toBeInTheDocument()
    expect(card.queryByRole('link', { name: 'Talk' })).not.toBeInTheDocument()
  })

  it.each([403, 404])('leaves out the place when the node refuses the chart with %i, and says nothing of a failure', async (status) => {
    show('/talk', { [CHART]: () => json({ error: 'no' }, status) })
    await restOnLead()
    const card = await cardOf('Lead')
    expect(await card.findByText('App')).toBeInTheDocument()
    await waitFor(() => expect(card.queryByRole('status')).not.toBeInTheDocument())
    expect(card.queryByRole('alert')).not.toBeInTheDocument()
    expect(card.getByRole('heading', { name: /Assigned tasks/ })).toBeInTheDocument()
    expect(card.queryByRole('list', { name: 'Place in the organization' })).not.toBeInTheDocument()
    expect(card.queryByRole('link', { name: 'See in the org' })).not.toBeInTheDocument()
  })

  it('says that something could not be read, and reads it again at a press', async () => {
    let isDown = true
    show('/talk', { [CHART]: () => (isDown ? json({ error: 'down' }, 500) : json(chartSample)) })
    await restOnLead()
    const card = await cardOf('Lead')
    expect(await card.findByRole('alert')).toHaveTextContent('Could not be read')
    expect(card.queryByRole('list', { name: 'Place in the organization' })).not.toBeInTheDocument()
    // What was read stands.
    expect(card.getByRole('heading', { name: /Assigned tasks/ })).toBeInTheDocument()
    isDown = false
    fireEvent.click(card.getByRole('button', { name: 'Read again' }))
    expect(await card.findByRole('list', { name: 'Place in the organization' })).toBeInTheDocument()
    expect(card.queryByRole('alert')).not.toBeInTheDocument()
  })
})

describe('the card on the pages of the organization', () => {
  it('opens on a row of the tree, with the state that the teams tell, and a press on the row still opens their page', async () => {
    const { history } = show('/org/acme')
    const name = await screen.findByRole('button', { name: 'App lead' })
    rest(name)
    const card = await cardOf('App lead')
    expect(await card.findByText('Working', { selector: 'em' })).toBeInTheDocument()
    expect(card.getByRole('link', { name: 'Talk' })).toHaveAttribute('href', '/talk/acme/app/lead')
    await userEvent.click(name)
    expect(history.location.search).toContain('person=app-lead')
  })

  it('opens at a press on who answers for a unit, who has a state as on their own page and no conversation as a person', async () => {
    const { asked } = show('/org/acme/product')
    await userEvent.click(within(await screen.findByRole('group', { name: 'Head: Alice' })).getByRole('button', { name: 'Alice' }))
    const card = await cardOf('Alice')
    expect(await card.findByRole('list', { name: 'Place in the organization' })).toBeInTheDocument()
    expect(card.getByText('Working', { selector: 'em' })).toBeInTheDocument()
    expect(card.queryByRole('link', { name: 'Talk' })).not.toBeInTheDocument()
    expect(asked).not.toContain(PLAN)
    expect(card.queryByText('No steps')).not.toBeInTheDocument()
  })

  it('finds who holds an open task by the name their team has for them', async () => {
    show('/org/acme/app?tab=tasks&task=app%2Fapp%2313&heldBy=app-lead')
    await userEvent.click(await screen.findByRole('button', { name: 'lead' }))
    const card = await cardOf('lead')
    expect(await card.findByRole('link', { name: 'See in the org' })).toHaveAttribute('href', '/org/acme/app?person=app-lead')
  })

  it('opens on a member and on the one who signed a change', async () => {
    const { unmount } = show('/org?page=members')
    rest((await screen.findByText('Carol')).closest('.mb-who') as Element)
    expect(await cardOf('Carol')).toBeDefined()
    unmount()
    show('/org?page=history')
    // The button of the account has the viewer's name too.
    const [signer] = await screen.findAllByText('Alice', { selector: '.hs-signer b' })
    await userEvent.click(signer as HTMLElement)
    expect(await (await cardOf('Alice')).findByRole('link', { name: 'See in the org' })).toHaveAttribute('href', '/org/acme/product?person=alice')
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
