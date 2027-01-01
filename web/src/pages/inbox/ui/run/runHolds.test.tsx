import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { TeamRequest, TeamView } from '@/api/teamview'
import { openDecide } from '@/test/inboxMenus'
import { playPopovers } from '@/test/popovers'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode, testKeyStore } from '@/test/testDevice'
import { PROPOSAL_OPEN } from '@/test/views'
import { warmInbox } from '@/test/warmPages'
import { HELD_MS } from './useHeldBack'

// An answer belongs to what its writer saw: answering one by one, a send stops for a changed request by the rule that stops it on the request itself.

beforeAll(() => warmInbox())
beforeEach(() => {
  playPopovers()
  vi.useFakeTimers({ shouldAdvanceTime: true })
})
afterEach(() => vi.useRealTimers())

const PROPOSAL = 'Add a second frontend agent'
const PENDING = 'Drop support for the old export format?'
const PROPOSAL_ID = 'r-20261124-113000-c3d4'
const CHANGED = 'The contents differ from what you read. Read them again to be able to decide.'
/** Long enough for an option that was pressed to be the answer. */
const PRESSED = 300

type Change = (request: TeamRequest) => Partial<TeamRequest>
const CHANGES: [string, Change][] = [
  ['title', () => ({ title: 'Add two frontend agents' })],
  ['context', () => ({ context: 'It costs twice as much.' })],
  ['document', () => ({ document: '# The plan\n\nIt costs twice as much.' })],
  ['text of an option', ({ options }) => ({ options: options.map((option) => ({ ...option, detail: 'For a year, and not for two weeks.' })) })],
  ['explanation', ({ explanation }) => (explanation === undefined ? {} : { explanation: { ...explanation, summary: 'Decide this instead.' } })],
]

/** A node with two requests that wait, whose proposal can say something else from a moment on. */
function changeableNode() {
  const node = createTestNode({ richRequests: true })
  const handle = node.handle.bind(node)
  let change: Change | undefined
  vi.spyOn(node, 'handle').mockImplementation(async (request) => {
    const response = await handle(request)
    if (!new URL(request.url).pathname.endsWith('/teams/app/view')) return response
    const body = (await response.json()) as { view: TeamView }
    const requests = body.view.requests.filter(({ title }) => title !== PENDING).map((one) => (one.id === PROPOSAL_ID ? { ...one, ...change?.(one) } : one))
    return Response.json({ ...body, view: { ...body.view, requests } })
  })
  const changeTo = async (next: Change): Promise<void> => {
    change = next
    await refreshQueries()
  }
  return { node, changeTo }
}

const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms))
const run = async () => within(await screen.findByRole('dialog', { name: 'One by one' }))
const approve = async () => (await run()).findByRole('button', { name: /Approve/ })
/** The proposal is the open one, whatever its title says now. */
const isProposalOpen = async () => (await run()).queryByRole('button', { name: /Approve/ }) !== null

/** Leaves the others for last until the proposal is open. */
async function bringProposal(user: ReturnType<typeof userEvent.setup>) {
  for (let turn = 0; turn < 3 && !(await isProposalOpen()); turn += 1) await user.click(await (await run()).findByRole('button', { name: /^Skip/ }))
  await approve()
}

async function startRun(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByRole('button', { name: 'One by one' }))
  await run()
  await bringProposal(user)
  await waitFor(() => expect(document.querySelector('.run .inbox-explanation')).not.toBeNull())
}

async function start(path = '/desk') {
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime })
  const { node, changeTo } = changeableNode()
  const app = renderApp({ path, node, keyStore: testKeyStore() })
  return { ...app, user, node, changeTo }
}

async function writeNote(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await (await run()).findByRole('button', { name: 'Add a comment' }))
  await user.type((await run()).getByRole('textbox', { name: 'Comment' }), 'For two weeks.')
}

describe('a request that changes while it is answered one by one', () => {
  it.each(CHANGES)('holds the answer once its %s changed, keeps the words, and asks first after it was read', async (_what, change) => {
    const { user, node, changeTo } = await start()
    await startRun(user)
    await writeNote(user)
    await changeTo(change)
    expect(await (await run()).findByText(CHANGED)).toBeVisible()
    expect(await approve()).toBeDisabled()
    await pass(PRESSED + HELD_MS)
    expect(node.decisions()).toHaveLength(0)
    await user.click((await run()).getByRole('button', { name: 'I have read it' }))
    expect((await run()).getByRole('textbox', { name: 'Comment' })).toHaveValue('For two weeks.')
    await user.click(await approve())
    const asked = await screen.findByRole('alertdialog', { name: 'Decide on “Approve”?' })
    await user.click(within(asked).getByRole('button', { name: 'Decide' }))
    await pass(PRESSED + HELD_MS)
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ text: 'For two weeks.' })
    expect(node.decisions()[0]).toHaveProperty('choice')
  })
})

describe('an answer whose request changes before it is sent', () => {
  it.each(CHANGES)('is not sent once the %s changed, and the change is shown with the words and the choice kept', async (_what, change) => {
    const { user, node, changeTo } = await start(PROPOSAL_OPEN)
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    await startRun(user)
    await writeNote(user)
    await user.click(await approve())
    await pass(PRESSED)
    await changeTo(change)
    await pass(HELD_MS)
    expect(await screen.findByText('“Approve” could not be sent. The request has changed since. Read it again.')).toBeVisible()
    expect(node.decisions()).toHaveLength(0)
    await bringProposal(user)
    expect(await (await run()).findByText(CHANGED)).toBeVisible()
    expect((await run()).getByRole('textbox', { name: 'Comment' })).toHaveValue('For two weeks.')
    expect(await approve()).toBeDisabled()
    await user.keyboard('{Escape}')
    expect((await openDecide()).getByRole('checkbox', { name: /Approve/ })).toBeChecked()
  })
})

describe('a request that says what it said', () => {
  it('is answered with no question, also once it was read again', async () => {
    const { user, node } = await start()
    await startRun(user)
    await refreshQueries()
    expect((await run()).queryByText(CHANGED)).not.toBeInTheDocument()
    await user.click(await approve())
    await pass(PRESSED)
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    await pass(HELD_MS)
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
  })
})

describe('the confirmation after a changed request was read', () => {
  const change: Change = () => ({ context: 'It costs twice as much.' })

  it('is over once it was cancelled: the next answer goes as every other', async () => {
    const { user, node, changeTo } = await start()
    await startRun(user)
    await changeTo(change)
    await user.click(await (await run()).findByRole('button', { name: 'I have read it' }))
    await user.click(await approve())
    await user.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
    await user.click(await approve())
    await pass(PRESSED)
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    await pass(HELD_MS)
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
  })

  it('is over once it was answered: taken back, the same answer goes with no question', async () => {
    const { user, node, changeTo } = await start()
    await startRun(user)
    await changeTo(change)
    await user.click(await (await run()).findByRole('button', { name: 'I have read it' }))
    await user.click(await approve())
    await user.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Decide' }))
    await user.keyboard('z')
    await user.click(await approve())
    await pass(PRESSED)
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    await pass(HELD_MS)
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
  })

  it('comes before a comment too, as on the request itself', async () => {
    const { user, node, changeTo } = await start()
    await startRun(user)
    await user.click((await run()).getByRole('button', { name: /^Comments/ }))
    await user.type(await (await run()).findByRole('textbox', { name: 'Comment' }), 'A question.')
    await changeTo(change)
    expect(await (await run()).findByRole('button', { name: 'Send a comment' })).toBeDisabled()
    await user.click((await run()).getByRole('button', { name: 'I have read it' }))
    await user.click((await run()).getByRole('button', { name: 'Send a comment' }))
    const asked = await screen.findByRole('alertdialog', { name: 'Send this?' })
    expect(node.decisions()).toHaveLength(0)
    const sentAt = Date.now()
    await user.click(within(asked).getByRole('button', { name: 'Send a comment' }))
    // A comment goes as soon as it is signed: it is not held back as an answer is.
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(Date.now() - sentAt).toBeLessThan(HELD_MS)
    expect(node.decisions()[0]).toMatchObject({ text: 'A question.' })
    expect(node.decisions()[0]).not.toHaveProperty('choice')
  })

  it('is asked for until it is answered: a request that changes under it asks again', async () => {
    const { user, node, changeTo } = await start()
    await startRun(user)
    await changeTo(({ explanation }) => (explanation === undefined ? {} : { explanation: { ...explanation, summary: 'Decide this instead.' } }))
    await user.click(await (await run()).findByRole('button', { name: 'I have read it' }))
    await user.click(await approve())
    await screen.findByRole('alertdialog')
    await changeTo(({ explanation }) => (explanation === undefined ? {} : { context: 'It costs twice as much.', explanation: { ...explanation, summary: 'Decide this instead.' } }))
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull())
    await user.click(await (await run()).findByRole('button', { name: 'I have read it' }))
    await user.click(await approve())
    expect(await screen.findByRole('alertdialog')).toBeVisible()
    await pass(PRESSED + HELD_MS)
    expect(node.decisions()).toHaveLength(0)
  })

  it('holds what had changed on the request itself before the screen was opened', async () => {
    const { user, changeTo } = await start(PROPOSAL_OPEN)
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    await changeTo(() => ({ context: 'It costs twice as much.' }))
    await screen.findByText(CHANGED)
    await startRun(user)
    expect(await (await run()).findByText(CHANGED)).toBeVisible()
    expect(await approve()).toBeDisabled()
  })
})
