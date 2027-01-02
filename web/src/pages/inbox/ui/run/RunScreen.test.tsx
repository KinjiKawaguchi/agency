import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { sampleTeamView, type TeamView } from '@/api/teamview'
import { openComments, openDecide } from '@/test/inboxMenus'
import { playPopovers } from '@/test/popovers'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode, envelope, testKeyStore } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { HELD_MS } from './useHeldBack'
import * as move from './move'
import { runScreen } from './parts'

beforeAll(() => warmInbox())
beforeEach(() => {
  playPopovers()
  vi.useFakeTimers({ shouldAdvanceTime: true })
})
afterEach(() => vi.useRealTimers())

const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'
const PENDING = 'Drop support for the old export format?'

const run = () => screen.findByRole('dialog', { name: 'One by one' })
const isOpen = async (title: string) => within(await run()).findByRole('heading', { level: 2, name: title })
const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms))
/** Long enough for an option that was pressed to be the answer. */
const PRESSED = 300
const option = async (name: RegExp) => within(await run()).findByRole('button', { name })

/** Starts the screen, and brings the request to the front by leaving the others for last. */
async function start(title = PROPOSAL, node = createTestNode()) {
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime })
  const app = renderApp({ path: '/desk', node, keyStore: testKeyStore() })
  await user.click(await screen.findByRole('button', { name: 'One by one' }))
  await run()
  for (let turn = 0; turn < 3 && within(await run()).queryByRole('heading', { level: 2, name: title }) === null; turn += 1) await user.click(await option(/^Skip/))
  await isOpen(title)
  return { ...app, user }
}

describe('going through the requests one after another', () => {
  it('opens each that waits over the page, which is out of reach, and says how many are left', async () => {
    await start()
    const box = await run()
    expect(within(box).getByText('3 left')).toBeInTheDocument()
    expect(within(box).getByRole('progressbar', { name: 'Requests handled' })).toHaveAttribute('aria-valuemax', '3')
    expect(screen.getByRole('region', { name: 'Inbox', hidden: true }).closest('[inert]')).not.toBeNull()
    // The answers stand at its foot: the head has no buttons of its own.
    expect(within(box).queryByRole('button', { name: 'Decide' })).not.toBeInTheDocument()
  })

  it('goes on to the next at a press on an option, and signs and sends the answer once five seconds are over', async () => {
    const { user, node } = await start()
    await user.click(await option(/Approve/))
    await pass(PRESSED)
    expect(await screen.findByText('Decided on “Approve”')).toBeInTheDocument()
    expect(within(await run()).queryByRole('heading', { level: 2, name: PROPOSAL })).not.toBeInTheDocument()
    expect(within(await run()).getByText('2 left')).toBeInTheDocument()
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    await pass(HELD_MS - 1000)
    expect(node.decisions()).toHaveLength(0)
    await pass(1500)
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'approve' })
    await waitFor(() => expect(screen.queryByText('Decided on “Approve”')).not.toBeInTheDocument())
  })

  it('takes the last answer back with z: the same request is open again with its words, and nothing is sent', async () => {
    const { user, node } = await start()
    await user.click(await option(/^Add a comment$/))
    await user.type(await screen.findByRole('textbox', { name: 'Comment' }), 'From next week.')
    await user.click(await option(/Approve/))
    await pass(PRESSED)
    await screen.findByText('Decided on “Approve”')
    await user.keyboard('z')
    await isOpen(PROPOSAL)
    const note = screen.getByRole('textbox', { name: 'Comment' })
    expect(note).toHaveValue('From next week.')
    expect(note).toHaveFocus()
    await pass(HELD_MS * 2)
    expect(node.decisions()).toHaveLength(0)
    expect(within(await run()).getByText('3 left')).toBeInTheDocument()
  })

  it('leaves the numbers to the options where there is no note, or where the request comes back by itself', async () => {
    const { user } = await start()
    await user.click(await option(/Approve/))
    await pass(PRESSED)
    await user.keyboard('z')
    await isOpen(PROPOSAL)
    expect(document.querySelector('.run-one')).toHaveFocus()
    await user.click(await option(/^Add a comment$/))
    await user.type(await screen.findByRole('textbox', { name: 'Comment' }), 'From next week.')
    for (let turn = 0; turn < 3; turn += 1) await user.click(await option(/^Skip/))
    await isOpen(PROPOSAL)
    expect(screen.getByRole('textbox', { name: 'Comment' })).toHaveValue('From next week.')
    expect(document.querySelector('.run-one')).toHaveFocus()
  })

  it('sends nothing where the screen is left within the five seconds, says so, and leaves the request in the inbox', async () => {
    const { user, node } = await start()
    await user.click(await option(/Approve/))
    await pass(PRESSED)
    await user.keyboard('{Escape}')
    expect(await screen.findByText(`Your choice on “${PROPOSAL}” was not sent. The request is still in the inbox.`)).toBeInTheDocument()
    expect(screen.queryByRole('dialog', { name: 'One by one' })).not.toBeInTheDocument()
    await pass(HELD_MS * 2)
    expect(node.decisions()).toHaveLength(0)
    expect(screen.getByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    expect(screen.getByRole('region', { name: 'Inbox' }).closest('[inert]')).toBeNull()
  })

  it('cancels the pending answer as soon as the exit animation begins', async () => {
    const { user, node } = await start()
    await user.click(await option(/Approve/))
    await pass(PRESSED)
    const animation = vi.spyOn(move, 'shrink').mockImplementation(() => undefined)
    try {
      await user.keyboard('{Escape}')
      expect(animation).toHaveBeenCalledOnce()
      expect(window.sessionStorage.getItem('agency.heldAnswers.alice')).toBeNull()
      expect(await screen.findByText(/was not sent/)).toBeInTheDocument()
      await pass(HELD_MS)
      expect(node.decisions()).toHaveLength(0)
    } finally {
      animation.mockRestore()
    }
  })

  it('keeps the request open behind the screen when leaving cancels its answer', async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime })
    const { node } = renderApp({ path: '/desk?item=acme:app:r-20261124-113000-c3d4', node: createTestNode(), keyStore: testKeyStore() })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    await user.click(await screen.findByRole('button', { name: 'One by one' }))
    for (let turn = 0; turn < 3 && within(await run()).queryByRole('heading', { level: 2, name: PROPOSAL }) === null; turn += 1) await user.click(await option(/^Skip/))
    await isOpen(PROPOSAL)
    await user.click(await option(/Approve/))
    await pass(PRESSED)
    await user.keyboard('{Escape}')
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'One by one' })).not.toBeInTheDocument())
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeVisible()
    await pass(HELD_MS)
    expect(node.decisions()).toEqual([])
  })

  it('names the request when signing fails after the screen is gone', async () => {
    const { user, node } = await start()
    let refuse: (error: Error) => void = () => undefined
    const sign = vi.spyOn(envelope, 'signEnvelope').mockImplementationOnce(() => new Promise((_, reject) => { refuse = reject }))
    try {
      await user.click(await option(/Approve/))
      await pass(PRESSED + HELD_MS)
      expect(sign).toHaveBeenCalledOnce()
      await user.keyboard('{Escape}')
      await waitFor(() => expect(screen.queryByRole('dialog', { name: 'One by one' })).not.toBeInTheDocument())
      await act(async () => refuse(new Error('Declined')))
      expect(await screen.findByText(`Answer to “${PROPOSAL}” — Could not send.`, { exact: false })).toBeInTheDocument()
      expect(node.decisions()).toEqual([])
    } finally {
      sign.mockRestore()
    }
  })

  it('says after a reload that an answer that was held back was not sent, once', async () => {
    window.sessionStorage.setItem('agency.heldAnswers.alice', JSON.stringify([PROPOSAL]))
    const { unmount } = renderApp({ path: '/desk' })
    expect(await screen.findByText(`Your choice on “${PROPOSAL}” was not sent. The request is still in the inbox.`)).toBeInTheDocument()
    unmount()
    renderApp({ path: '/desk' })
    await screen.findByRole('button', { name: 'One by one' })
    expect(screen.queryByText(/was not sent/)).not.toBeInTheDocument()
  })

  it('keeps for a reload that an answer is held back, by its title alone, and only for that long', async () => {
    const { user } = await start()
    await user.click(await option(/Approve/))
    await pass(PRESSED)
    expect(window.sessionStorage.getItem('agency.heldAnswers.alice')).toBe(JSON.stringify([PROPOSAL]))
    await pass(HELD_MS)
    await waitFor(() => expect(window.sessionStorage.getItem('agency.heldAnswers.alice')).toBeNull())
  })

  it('keeps the unsent note while signing and removes it once the answer reaches the outbox', async () => {
    const { user, node } = await start()
    const signWith = envelope.signEnvelope
    let release: () => void = () => undefined
    const device = new Promise<void>((resolve) => { release = resolve })
    const sign = vi.spyOn(envelope, 'signEnvelope').mockImplementationOnce(async (...args) => {
      await device
      return signWith(...args)
    })
    try {
      await user.click(await option(/Approve/))
      await pass(PRESSED + HELD_MS)
      expect(sign).toHaveBeenCalledOnce()
      expect(window.sessionStorage.getItem('agency.heldAnswers.alice')).toBe(JSON.stringify([PROPOSAL]))
      expect(node.decisions()).toEqual([])
      await act(async () => release())
      await waitFor(() => expect(node.decisions()).toHaveLength(1))
      expect(window.sessionStorage.getItem('agency.heldAnswers.alice')).toBeNull()
    } finally {
      release()
      sign.mockRestore()
    }
  })

  it.each([
    ['while pressed', { context: 'It costs twice as much.' }],
    ['during undo', { context: 'It costs twice as much.' }],
    ['only in its proposal document during undo', { document: '# The plan\n\nIt costs twice as much.' }],
    ['as the screen closes', { context: 'It costs twice as much.' }],
  ] as const)('does not sign an answer when the request changes %s', async (when, change) => {
    const node = createTestNode()
    let isChanged = false
    // The node's own answer, with other words in the request once it changed.
    const handle = node.handle
    const changing = {
      ...node,
      handle: async (request: Request) => {
        const response = await handle(request)
        if (!isChanged || !request.url.endsWith('/teams/app/view')) return response
        const body = (await response.json()) as { view: TeamView }
        return Response.json({ ...body, view: { ...body.view, requests: body.view.requests.map((one) => (one.title === PROPOSAL ? { ...one, ...change } : one)) } })
      },
    }
    const { user } = await start(PROPOSAL, changing)
    const approve = await option(/Approve/)
    await user.click(approve)
    expect(approve).toHaveAttribute('data-pressed')
    await pass(when === 'while pressed' ? 1 : PRESSED)
    isChanged = true
    await refreshQueries()
    await pass(PRESSED)
    if (when === 'while pressed') {
      expect(approve).not.toHaveAttribute('data-pressed')
      expect(within(await run()).getByRole('heading', { name: PROPOSAL })).toBeVisible()
    }
    if (when === 'as the screen closes') {
      const close = await option(/^Back to the inbox$/)
      await act(async () => {
        vi.advanceTimersByTime(HELD_MS)
        fireEvent.click(close)
      })
      expect(await screen.findByText(`Answer to “${PROPOSAL}” — The request has changed since. Read it again.`)).toBeInTheDocument()
      expect(node.decisions()).toHaveLength(0)
      return
    }
    await pass(HELD_MS)
    if (when !== 'while pressed') expect(await screen.findByText('“Approve” could not be sent. The request has changed since. Read it again.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Send again' })).not.toBeInTheDocument()
    expect(node.decisions()).toHaveLength(0)
    expect(within(await run()).getByText('3 left')).toBeInTheDocument()
  })

  it('returns a rejected signature to the queue and signs again only on an explicit retry', async () => {
    const { user, node } = await start()
    const sign = vi.spyOn(envelope, 'signEnvelope').mockRejectedValueOnce(new Error('Declined'))
    try {
      await user.click(await option(/Approve/))
      await pass(PRESSED)
      expect(sign).not.toHaveBeenCalled()
      await pass(HELD_MS * 2)
      const retry = await option(/^Send again$/)
      expect(within(await run()).getByText('3 left')).toBeInTheDocument()
      expect(sign).toHaveBeenCalledTimes(1)
      expect(node.decisions()).toHaveLength(0)
      await user.click(retry)
      await waitFor(() => expect(node.decisions()).toHaveLength(1))
      expect(sign).toHaveBeenCalledTimes(2)
    } finally {
      sign.mockRestore()
    }
  })

  it('presses the options with their numbers, but not while something is typed', async () => {
    const { user, node } = await start()
    await user.click(await option(/^Add a comment$/))
    await user.type(await screen.findByRole('textbox', { name: 'Comment' }), '1')
    await pass(PRESSED)
    await isOpen(PROPOSAL)
    act(() => (document.activeElement as HTMLElement).blur())
    await user.keyboard('1')
    await pass(PRESSED)
    await screen.findByText(/^Decided on/)
    await pass(HELD_MS)
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'approve', text: '1' })
  })

  it('has the keys for itself: nothing is chosen or sent in the request that is open behind it', async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime })
    const { node } = renderApp({ path: '/desk?item=acme:app:r-20261124-113000-c3d4', node: createTestNode(), keyStore: testKeyStore() })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    // Chosen before: the key that sends would send it.
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(await screen.findByRole('button', { name: 'One by one' }))
    await run()
    await user.keyboard('{Control>}{Enter}{/Control}{Meta>}{Enter}{/Meta}')
    await pass(HELD_MS * 2)
    expect(node.decisions()).toHaveLength(0)
  })

  it('leaves the open one for last with the right arrow', async () => {
    const { user } = await start()
    await user.keyboard('{ArrowRight}')
    await waitFor(async () => expect(within(await run()).queryByRole('heading', { level: 2, name: PROPOSAL })).not.toBeInTheDocument())
    await user.keyboard('{ArrowRight}{ArrowRight}')
    await isOpen(PROPOSAL)
  })

  it('goes to the end: what came of them all, and then the inbox again by itself', async () => {
    const { user, node } = await start()
    await user.click(await option(/Approve/))
    await pass(PRESSED)
    for (let turn = 0; turn < 2; turn += 1) {
      const answers = (await run()).querySelector<HTMLElement>('.dock-option')
      if (answers !== null) await user.click(answers)
      else {
        await user.type(within(await run()).getByRole('textbox', { name: 'Reply' }), 'The one we run now.')
        await user.click(await option(/^Reply$/))
      }
      await pass(PRESSED)
    }
    expect(await screen.findByRole('heading', { level: 2, name: '3 requests handled' })).toBeInTheDocument()
    expect(within(await run()).getByText('Done')).toBeInTheDocument()
    expect(within(await run()).getByText('awaiting confirmation')).toHaveTextContent('3awaiting confirmation')
    expect(within(await run()).queryByText('decided')).not.toBeInTheDocument()
    await pass(HELD_MS)
    await waitFor(() => expect(node.decisions()).toHaveLength(3))
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'One by one' })).not.toBeInTheDocument())
    expect(screen.getByRole('region', { name: 'Inbox' })).toBeInTheDocument()
  })

  it('replies to a question in words alone, and holds that back too', async () => {
    const { user, node } = await start(QUESTION)
    const add = within(await run()).queryByRole('button', { name: 'Add a comment' })
    if (add !== null) await user.click(add)
    await user.type(await within(await run()).findByRole('textbox'), 'The one we run now.')
    await user.click(await option(/^Reply$/))
    expect(await screen.findByText('Replied')).toBeInTheDocument()
    expect(node.decisions()).toHaveLength(0)
    await pass(HELD_MS)
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ text: 'The one we run now.' })
    expect(node.decisions()[0]).not.toHaveProperty('choice')
  })

  it('marks no draft on the button of the comments, as the words stay in sight at the foot', async () => {
    const { user } = await start(PROPOSAL)
    await user.click(await option(/^Add a comment$/))
    await user.type(within(await run()).getByRole('textbox', { name: 'Comment' }), 'Keep it.')
    expect(within(await run()).getByRole('textbox', { name: 'Comment' })).toHaveValue('Keep it.')
    expect((await run()).querySelector('.draft-mark')).toBeNull()
  })

  it('counts the accepted answers and reports the refused one in the summary', async () => {
    const node = createTestNode()
    const answering = {
      ...node,
      handle: async (request: Request) => {
        if (request.method !== 'POST' || !request.url.endsWith('/envelopes')) return node.handle(request)
        const { envelope: { body } } = await request.clone().json() as { envelope: { body: { target: string; account: string } } }
        if (body.target !== 'r-20261124-113000-c3d4') return node.handle(request)
        return Response.json({ error: `the team's node refused: no request ${body.target} waits for a decision from ${body.account}` }, { status: 409 })
      },
    }
    const { user } = await start(PROPOSAL, answering)
    await user.click(await option(/Approve/))
    await pass(PRESSED)
    for (let turn = 0; turn < 2; turn += 1) {
      const answer = (await run()).querySelector<HTMLElement>('.dock-option')
      if (answer !== null) await user.click(answer)
      else {
        await user.type(within(await run()).getByRole('textbox', { name: 'Reply' }), 'My answer.')
        await user.click(await option(/^Reply$/))
      }
      await pass(PRESSED)
    }
    await pass(HELD_MS)
    await waitFor(() => expect(node.decisions()).toHaveLength(2))
    expect((await run()).querySelector('.run-end')).toHaveTextContent('1not sent')
    expect((await run()).querySelector('.run-end')).toHaveTextContent('2decided')
  })

  it.each([409, 202])('tells an answer that may have taken effect apart from those not sent, refused at once or later (%i)', async (status) => {
    const node = createTestNode()
    let logged: unknown
    const state = { kind: 'refused', message: 'The node stopped.', code: 'envelopeCutShort' }
    const answering: typeof node = {
      ...node,
      handle: async (request: Request) => {
        if (logged !== undefined && new URL(request.url).pathname === '/api/decisions') return Response.json({ entries: [logged] })
        if (request.method !== 'POST' || !request.url.endsWith('/envelopes')) return node.handle(request)
        const { envelope: { body } } = await request.clone().json() as { envelope: { body: { id: string; kind: string; target: string; at: string } } }
        if (body.target !== 'r-20261124-113000-c3d4') return node.handle(request)
        if (status === 409) return Response.json({ error: state.message, code: state.code }, { status })
        logged = { id: body.id, kind: body.kind, target: body.target, org: 'acme', team: 'app', text: '', decidedAt: body.at, state }
        return Response.json({ outcome: 'queued' }, { status })
      },
    }
    const { user } = await start(PROPOSAL, answering)
    await user.click(await option(/Approve/))
    await pass(PRESSED)
    for (let turn = 0; turn < 2; turn += 1) {
      const answer = (await run()).querySelector<HTMLElement>('.dock-option')
      if (answer !== null) await user.click(answer)
      else {
        await user.type(within(await run()).getByRole('textbox', { name: 'Reply' }), 'My answer.')
        await user.click(await option(/^Reply$/))
      }
      await pass(PRESSED)
    }
    await pass(HELD_MS)
    await waitFor(() => expect(node.decisions()).toHaveLength(2))
    await refreshQueries()
    await waitFor(async () => expect((await run()).querySelector('.run-end')).toHaveTextContent('1not known if it took effect'))
    expect((await run()).querySelector('.run-end')).not.toHaveTextContent('not sent')
  })

  it('keeps Undo available for a pending reply while reporting a comment on the next request', async () => {
    const { user, node } = await start(QUESTION)
    await user.click(await option(/^Add a comment$/))
    await user.type(within(await run()).getByRole('textbox', { name: 'Comment' }), 'Keep it.')
    await user.click(await option(/^Reply$/))
    if (!within(await run()).queryByRole('heading', { name: PROPOSAL })) await user.keyboard('{ArrowRight}')
    await isOpen(PROPOSAL)
    await user.keyboard('c')
    const comments = within(await screen.findByRole('complementary', { name: 'Comments' }))
    await user.type(comments.getByRole('textbox', { name: 'Comment' }), 'Which date?')
    await user.click(comments.getByRole('button', { name: 'Send a comment' }))
    await screen.findByText(/^Commented to/)
    expect(within(await run()).getByRole('button', { name: /^Undo/ })).toBeInTheDocument()
    await user.keyboard('z')
    await isOpen(QUESTION)
    await pass(HELD_MS)
    expect(node.decisions()).toMatchObject([{ text: 'Which date?' }])
  })

  it('puts a request off, and takes that back', async () => {
    const { user, node } = await start(PENDING, createTestNode({ requestHolds: true }))
    const later = await option(/^Put off$/)
    await user.click(later)
    act(() => document.getElementById(later.getAttribute('popovertarget') ?? '')?.showPopover())
    await user.click(await screen.findByRole('button', { name: 'No time' }))
    await waitFor(() => expect(document.querySelector('.run-last')).toHaveTextContent(/^On hold/))
    expect(Object.keys(node.heldRequests())).toHaveLength(1)
    expect(within(await run()).queryByRole('heading', { level: 2, name: PENDING })).not.toBeInTheDocument()
    await user.click(await option(/^Undo/))
    await waitFor(() => expect(node.heldRequests()).toEqual({}))
    await isOpen(PENDING)
  })
})

describe('the way into it', () => {
  it('does not mark a reply as seen while the comments are behind the screen', async () => {
    const id = 'r-20261124-113000-c3d4'
    const at = '2026-11-24T12:00:00Z'
    const view = { ...sampleTeamView, requests: sampleTeamView.requests.map((one) => (one.id === id ? { ...one, thread: [{ from: 'lead', text: 'Is it ready?', at }] } : one)) }
    const node = createTestNode({ requestHolds: true, view, inTalk: { [id]: { repliedAt: at, isUnread: true } } })
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime })
    renderApp({ path: `/desk?item=acme:app:${id}`, node })
    await screen.findByRole('heading', { level: 2, name: PROPOSAL })
    await openComments()
    await user.click(await screen.findByRole('button', { name: 'One by one' }))
    await run()
    await pass(1400)
    expect(node.seenThreads()).toEqual([])
    await user.click(await option(/^Back to the inbox$/))
    await screen.findByRole('complementary', { name: 'Comments' })
    await pass(1400)
    await waitFor(() => expect(node.seenThreads()).toEqual([{ request: id, upTo: at }]))
  })

  it('lets the viewer retry when the files for the screen do not load', async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime })
    const { node } = renderApp({ path: '/desk' })
    const start = await screen.findByRole('button', { name: 'One by one' })
    const missing = vi.spyOn(runScreen, 'now').mockReturnValue(undefined)
    const failed = vi.spyOn(runScreen, 'load').mockRejectedValue(new TypeError('Failed to fetch dynamically imported module'))
    try {
      await user.click(start)
      await screen.findByRole('button', { name: 'Load again' })
      expect(node.decisions()).toHaveLength(0)
    } finally {
      missing.mockRestore()
      failed.mockRestore()
    }
    await user.click(screen.getByRole('button', { name: 'Load again' }))
    expect(within(await run()).getByText('3 left')).toBeInTheDocument()
  })

  it('is not there for one request alone', async () => {
    renderApp({ path: '/desk', node: createTestNode({ view: { ...sampleTeamView, requests: sampleTeamView.requests.filter((request) => request.title === PROPOSAL) } }) })
    await screen.findByRole('option', { name: new RegExp(PROPOSAL) })
    await screen.findByRole('searchbox')
    expect(screen.queryByRole('button', { name: 'One by one' })).not.toBeInTheDocument()
  })
})
