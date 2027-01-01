import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { keptDrafts, draftOf } from '@/entities/draft'
import type { createMockNode } from '@/mock/node'
import { handledNow, openDecide } from '@/test/inboxMenus'
import { pile } from '@/test/pile'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { loadOutbox, OUTBOX_STORAGE_KEY } from '@/entities/outbox'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

const PROPOSAL = 'Add a second frontend agent'
const PENDING = 'Drop support for the old export format?'
const ENVELOPES = /\/envelopes$/

const isEnvelope = (request: Request): boolean => request.method === 'POST' && ENVELOPES.test(new URL(request.url, 'http://mock.local').pathname)
const json = (status: number, body: unknown, headers: Record<string, string> = {}): Response => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json', ...headers } })
/** The browser's kept answers are shown here while they are on their way. */
const recent = () => handledNow()
const rowOf = (title: string): HTMLElement | undefined => within(recent() ?? document.body).queryAllByRole('listitem').find((row) => row.textContent?.includes(title))
const failedRow = (): HTMLElement | undefined => document.querySelector<HTMLElement>('.failed-answer-rows details') ?? undefined

const noStateWords = (): void => {
  for (const words of ['Sending…', 'Sending decisions', 'Not sent yet', 'Saved, not delivered', 'Delivered', 'Applied']) expect(screen.queryByText(new RegExp(words)), words).not.toBeInTheDocument()
}
/** A decision that is being tried again says so, and when the next try is: the one state of its way that the inbox tells, as the iPhone does. The other words of the way stay out. */
const noStateWordsButRetrying = (): void => {
  for (const words of ['Sending…', 'Sending decisions', 'Saved, not delivered', 'Delivered', 'Applied']) expect(screen.queryByText(new RegExp(words)), words).not.toBeInTheDocument()
}

/** A client for a mock node whose decisions are answered as the test says, and counted: `answer(attempt, request)` gives a response, or rejects for a lost connection. */
function clientWith(node: ReturnType<typeof createMockNode>, answer: (attempt: number, request: Request) => Promise<Response | undefined> | Response | undefined) {
  const seen: Request[] = []
  const bodies: unknown[] = []
  const client = createApiClient(async (request) => {
    if (!isEnvelope(request)) return node.handle(request)
    seen.push(request.clone())
    bodies.push(await request.clone().json())
    return (await answer(seen.length, request)) ?? node.handle(request)
  })
  return { client, seen, bodies }
}

async function approve(user: ReturnType<typeof userEvent.setup>) {
  await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
  await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
}

describe('deciding without waiting for the node', () => {
  it('allows the next request immediately and tells the decision among the recent ones with nothing of how far it has got', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    let release: () => void = () => undefined
    const held = new Promise<void>((resolve) => {
      release = resolve
    })
    const { client } = clientWith(node, async () => {
      await held
      return undefined
    })
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await approve(user)
    const next = await screen.findByRole('button', { name: 'Next request' })
    noStateWords()
    await user.click(next)
    expect(await screen.findByRole('heading', { level: 2, name: PENDING })).toBeInTheDocument()
    expect(pile.queryByText(PROPOSAL)).not.toBeInTheDocument()
    await waitFor(() => expect(rowOf(PROPOSAL)).toBeDefined())
    expect(rowOf(PROPOSAL)).toHaveTextContent('Chose “Approve”.')
    expect(failedRow()).toBeUndefined()
    noStateWords()
    expect(node.decisions()).toHaveLength(0)
    release()
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    await waitFor(() => expect(loadOutbox()).toEqual([]))
    expect(pile.queryByText(PROPOSAL)).not.toBeInTheDocument()
    await waitFor(() => expect(rowOf(PROPOSAL)).toBeDefined())
    noStateWords()
  })

  it('keeps the signed decision in the browser, so that a reload resumes it with the same envelope id', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const first = clientWith(node, () => Promise.reject(new TypeError('Failed to fetch')))
    const shown = renderApp({ path: PROPOSAL_OPEN, node, client: first.client, enrolled: true })
    await approve(user)
    await waitFor(() => expect(loadOutbox()).toHaveLength(1))
    const [kept] = loadOutbox()
    expect(kept?.itemKey).toBe('acme:app:r-20261124-113000-c3d4')
    shown.unmount()
    expect(window.localStorage.getItem(OUTBOX_STORAGE_KEY)).not.toBeNull()

    const second = clientWith(node, () => undefined)
    renderApp({ path: PROPOSAL_OPEN, node, client: second.client, enrolled: true })
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect((second.bodies[0] as { envelope: { body: { id: string } } }).envelope.body.id).toBe(kept?.id)
    await waitFor(() => expect(loadOutbox()).toEqual([]))
  })

  it('says of a connection that was lost only that it was not sent yet and when the next try is: the decision waits for it by itself, and is told as made', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const { client } = clientWith(node, () => Promise.reject(new TypeError('Failed to fetch')))
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await approve(user)
    await waitFor(() => expect(loadOutbox()[0]?.phase).toBe('retrying'))
    await waitFor(() => expect(rowOf(PROPOSAL)).toBeDefined())
    expect(rowOf(PROPOSAL)).toHaveTextContent('Chose “Approve”.')
    expect(failedRow()).toBeUndefined()
    noStateWordsButRetrying()
    expect(rowOf(PROPOSAL)).toHaveTextContent('Not sent yet. Next try in under a minute.')
    expect(screen.queryByText('Failed to fetch')).not.toBeInTheDocument()
    expect(pile.queryByText(PROPOSAL)).not.toBeInTheDocument()
  })

  it('keeps a stopped answer on its ordinary row and restores the draft only after deciding again', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const { client } = clientWith(node, () => json(409, { error: 'the team’s node refused: That request is not open.' }))
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Reject/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Not now.')
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    const row = await screen.findByRole('option', { name: /Add a second frontend agent.*Could not be sent/ })
    expect(row).toHaveTextContent('Could not be sent')
    const receipt = within(screen.getByRole('article', { name: PROPOSAL }))
    expect(receipt.getByText(/the team’s node refused: That request is not open\./)).toBeInTheDocument()
    expect(receipt.queryByText(/No decision has been made yet\./)).not.toBeInTheDocument()
    expect(receipt.queryByText(/does not reach the home node/)).not.toBeInTheDocument()
    expect(receipt.queryByRole('button', { name: 'Retry' })).not.toBeInTheDocument()
    expect(receipt.queryByRole('button', { name: 'Decide' })).not.toBeInTheDocument()
    expect(failedRow()).toBeUndefined()
    expect(rowOf(PROPOSAL)).toBeUndefined()
    expect(loadOutbox()).toHaveLength(1)
    await user.click(receipt.getByRole('button', { name: 'Decide again' }))
    expect(loadOutbox()).toEqual([])
    expect(row).not.toHaveTextContent('Could not be sent')
    expect((await openDecide()).getByRole('checkbox', { name: /Reject/ })).toBeChecked()
    expect(screen.getByRole('textbox', { name: /^Comment/ })).toHaveValue('Not now.')
    expect(node.decisions()).toHaveLength(0)
  })

  it('says on the row and on the card that it is not known if an answer took effect, when the team’s node stopped in the middle', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const { client } = clientWith(node, () => json(409, { error: 'The node stopped.', code: 'envelopeCutShort' }))
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await approve(user)
    const row = await screen.findByRole('option', { name: /Add a second frontend agent.*Not known if it took effect/ })
    expect(row).not.toHaveTextContent('Could not be sent')
    const receipt = within(screen.getByRole('article', { name: PROPOSAL }))
    expect(receipt.getByText('Not known if it took effect')).toBeVisible()
    expect(receipt.getByText(/^The team’s node stopped while it was applying this/)).toBeVisible()
    expect(receipt.queryByText('The decision could not be sent')).not.toBeInTheDocument()
    const notice = (await screen.findByText('Not known if 1 reply took effect')).closest<HTMLElement>('.inbox-notice') as HTMLElement
    expect(screen.queryByText('1 reply could not be sent')).not.toBeInTheDocument()
    await user.click(within(notice).getByRole('button', { name: 'Show' }))
    expect(row).toHaveFocus()
    expect(receipt.getByRole('button', { name: 'Decide again' })).toBeVisible()
  })

  it('says that the node did not accept it, and how to give the request back, when the node gave no reason: no line of an empty reason', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const { client } = clientWith(node, () => json(409, { error: '' }))
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await approve(user)
    expect(await screen.findByText('The node did not accept it.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Decide again' })).toBeInTheDocument()
  })

  it('does not offer to send a refused decision again, and gives the request back to decide anew once it is discarded: nothing goes out a second time', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const { client, bodies } = clientWith(node, (attempt) => (attempt === 1 ? json(409, { error: 'the team’s node refused: Try again later.' }) : undefined))
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await approve(user)
    const decideAgain = await screen.findByRole('button', { name: 'Decide again' })
    expect(screen.queryByRole('button', { name: 'Retry' })).not.toBeInTheDocument()
    await user.click(decideAgain)
    expect(bodies).toHaveLength(1)
    expect(node.decisions()).toHaveLength(0)
  })

  it('takes a 2xx as the node having it, whether it says queued or applied, and says nothing of a decision the node holds', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ outcome: 'queued' })
    renderApp({ path: PROPOSAL_OPEN, node, enrolled: true })
    await approve(user)
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    await waitFor(() => expect(loadOutbox()).toEqual([]))
    // The node's log says it is queued: the screen does not, and the request is not on the pile.
    await waitFor(() => expect(rowOf(PROPOSAL)).toBeDefined())
    noStateWords()
    expect(pile.queryByText(PROPOSAL)).not.toBeInTheDocument()
  })

  it('tries again after a busy node at the time the node asked for, and not sooner, with only when the next try is said of the wait', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const { client, seen } = clientWith(node, (attempt) => (attempt === 1 ? json(503, { error: 'the node cannot keep it' }, { 'retry-after': '90' }) : undefined))
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await approve(user)
    await waitFor(() => expect(loadOutbox()[0]?.phase).toBe('retrying'))
    // Asked to wait 90 seconds: not the page's own first wait of 5.
    expect(Date.parse(loadOutbox()[0]?.nextAt ?? '') - Date.now()).toBeGreaterThan(80_000)
    expect(failedRow()).toBeUndefined()
    noStateWordsButRetrying()
    expect(rowOf(PROPOSAL)).toHaveTextContent(/Not sent yet\. Next try in (1|2) minutes?\./)
    expect(seen).toHaveLength(1)
  })

  it('counts a failed answer in place of the request, and the request when it is given back', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const { client } = clientWith(node, () => json(409, { error: 'refused' }))
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    const before = document.title
    await approve(user)
    const decideAgain = await screen.findByRole('button', { name: 'Decide again' })
    await waitFor(() => expect(document.title).toBe(before))
    await user.click(decideAgain)
    await waitFor(() => expect(document.title).toBe(before))
  })

  it('forgets the draft once the decision is kept, so that a reload does not bring the typed words back', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const { client } = clientWith(node, () => Promise.reject(new TypeError('Failed to fetch')))
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Go.')
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    await waitFor(() => expect(loadOutbox()).toHaveLength(1))
    expect(draftOf(keptDrafts('alice').drafts, 'acme:app:r-20261124-113000-c3d4')).toEqual({ text: '', choice: null })
  })

  it('signs once when the button is pressed twice, and holds up nothing while it is signed', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, node: createTestNode(), enrolled: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    const decide = screen.getByRole('button', { name: 'Decide with “Approve”' })
    // Nothing is greyed or re-worded for the moment of signing.
    expect(decide).toBeEnabled()
    expect(screen.getByRole('checkbox', { name: /Reject/ })).toBeEnabled()
    expect(screen.getByRole('textbox', { name: /^Comment/ })).toBeEnabled()
    await user.dblClick(decide)
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    await new Promise((resolve) => setTimeout(resolve, 150))
    expect(node.decisions()).toHaveLength(1)
  })

  it('tells a decision once while this browser still keeps it and the node’s log already has it', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    let release: () => void = () => undefined
    const held = new Promise<void>((resolve) => {
      release = resolve
    })
    // The node has the decision, and its answer has not come back: the log lists it while the browser still keeps it.
    const { client } = clientWith(node, async (_attempt, request) => {
      const answered = await node.handle(request)
      await held
      return answered
    })
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await approve(user)
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(loadOutbox()).toHaveLength(1)
    await refreshQueries()
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(within(recent() ?? document.body).queryAllByRole('listitem').filter((row) => row.textContent?.includes(PROPOSAL))).toHaveLength(1)
    release()
  })

  it('keeps a decision that could not be sent in sight, whatever narrows the list', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const { client } = clientWith(node, () => json(409, { error: 'the team’s node refused: That request is not open.' }))
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await approve(user)
    const stopped = await screen.findByRole('option', { name: /Add a second frontend agent.*Could not be sent/ })
    await user.type(screen.getByRole('searchbox', { name: 'Search requests' }), 'zzzz')
    expect(stopped).toBeInTheDocument()
    await user.click(within(screen.getByRole('group', { name: 'Kind' })).getByRole('button', { name: 'Needs a signature' }))
    expect(stopped).toBeInTheDocument()
  })

  it('offers the first request still waiting when the second was decided', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    renderApp({ node, enrolled: true })
    await user.click(await pile.findByText(PENDING))
    expect(await screen.findByRole('heading', { level: 2, name: PENDING })).toBeInTheDocument()
    const box = await openDecide(PENDING)
    await user.type(box.getByRole('textbox', { name: 'Your answer' }), 'Drop it.')
    await user.click(box.getByRole('button', { name: 'Decide' }))
    await user.click(await screen.findByRole('button', { name: 'Next request' }))
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
  })

  it('keeps the request off the pile while the node holds its decision queued and the team’s view still lists it', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ outcome: 'queued' })
    let decided = false
    let listed: unknown
    const client = createApiClient(async (request) => {
      const path = new URL(request.url, 'http://mock.local').pathname
      if (request.method === 'GET' && path.endsWith('/teams/app/view')) {
        const answer = await node.handle(request)
        const body = (await answer.clone().json()) as { view: { requests: Array<{ id: string }> }; mine: string[] }
        // The node's own view of a team whose runtime has not applied the decision yet: the request is still listed.
        if (decided && listed !== undefined) return json(200, { ...body, view: { ...body.view, requests: [listed, ...body.view.requests] }, mine: [...body.mine, 'r-20261124-113000-c3d4'] })
        if (!decided) listed = body.view.requests.find((one) => one.id === 'r-20261124-113000-c3d4')
        return answer
      }
      if (isEnvelope(request)) decided = true
      return node.handle(request)
    })
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await approve(user)
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    await waitFor(() => expect(loadOutbox()).toEqual([]))
    await waitFor(() => expect(rowOf(PROPOSAL)).toBeDefined())
    // The view lists the request again, and the log says it is queued: it stays off the pile and out of the count.
    await new Promise((resolve) => setTimeout(resolve, 200))
    expect(pile.queryByText(PROPOSAL)).not.toBeInTheDocument()
    noStateWords()
  })

  it('leaves the decided request out of every count: the viewer’s own page, not only the desk', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ chart: 'sample' })
    const { client } = clientWith(node, () => new Promise<Response>(() => undefined))
    const { history } = renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    const waiting = async (): Promise<number> => {
      const line = await screen.findByText(/^\d+ requests? (is|are) waiting for your answer/, undefined, { timeout: 5000 })
      return Number(/^(\d+) request/.exec(line.textContent ?? '')?.[1])
    }
    history.push('/org/acme/studio?person=bob')
    const before = await waiting()
    expect(before).toBeGreaterThan(0)
    // The menu's entry: the person's page also has a link to the Inbox, to the requests that wait on them.
    await user.click(within(screen.getByRole('navigation', { name: 'Main menu' })).getByRole('link', { name: /Inbox/ }))
    await user.click(await screen.findByRole('option', { name: /Add a second frontend agent/ }))
    await approve(user)
    await waitFor(() => expect(loadOutbox()).toHaveLength(1))
    history.push('/org/acme/studio?person=bob')
    await waitFor(async () => expect(await waiting()).toBe(before - 1))
  })

  it('tells the decision once when the node has it, while what the node says of it is still being read', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    let release: () => void = () => undefined
    const held = new Promise<void>((resolve) => {
      release = resolve
    })
    const client = createApiClient(async (request) => {
      const path = new URL(request.url, 'http://mock.local').pathname
      // The team's read is slow, as a slow team node makes it.
      if (request.method === 'GET' && path.endsWith('/teams/app/view') && node.decisions().length > 0) await held
      return node.handle(request)
    })
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await approve(user)
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    await waitFor(() => expect(loadOutbox()).toEqual([]))
    expect(pile.queryByText(PROPOSAL)).not.toBeInTheDocument()
    await waitFor(() => expect(within(recent() ?? document.body).queryAllByRole('listitem').filter((row) => row.textContent?.includes(PROPOSAL))).toHaveLength(1))
    release()
  })

  it('tries what waits at once when the page is opened again, not at the time its backoff had set', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    // The node asked to wait an hour: the next try is an hour away.
    const first = clientWith(node, () => json(503, { error: 'the node cannot keep it' }, { 'retry-after': '3600' }))
    const shown = renderApp({ path: PROPOSAL_OPEN, node, client: first.client, enrolled: true })
    await approve(user)
    await waitFor(() => expect(loadOutbox()[0]?.phase).toBe('retrying'))
    expect(Date.parse(loadOutbox()[0]?.nextAt ?? '') - Date.now()).toBeGreaterThan(3_000_000)
    shown.unmount()
    const second = clientWith(node, () => undefined)
    renderApp({ path: PROPOSAL_OPEN, node, client: second.client, enrolled: true })
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    await waitFor(() => expect(loadOutbox()).toEqual([]))
  })
})
