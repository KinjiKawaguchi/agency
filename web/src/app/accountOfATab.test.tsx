import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { Me } from '@/api/clientApi'
import * as envelope from '@/device/envelope'
import * as message from '@/device/message'
import { openDecide } from '@/test/inboxMenus'
import { playPopovers } from '@/test/popovers'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode, testKeyStore } from '@/test/testDevice'
import { PROPOSAL_OPEN } from '@/test/views'
import { warmInbox, warmTalkPages } from '@/test/warmPages'

// What somebody wrote and did not send is theirs. A tab can have one account after another: each finds its own, and nothing of the others.

const PROPOSAL = 'Add a second frontend agent'
const WORDS = 'Not before the audit is over.'
const CHAT = '/talk/acme/app/lead'
/** Longer than an option that was pressed needs to be the answer. */
const PRESSED = 300
const HELD = 5000
/** Long enough for the page to be drawn for the account that was read. */
const DRAWN = 50
const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms))

beforeAll(async () => { await Promise.all([warmInbox(), warmTalkPages()]) })
beforeEach(() => {
  playPopovers()
  window.sessionStorage.clear()
  window.localStorage.clear()
  vi.useFakeTimers({ shouldAdvanceTime: true })
})
afterEach(() => {
  vi.restoreAllMocks()
  vi.useRealTimers()
})

/** A tab of alice, in which another account can sign in, with the page standing or loaded anew. */
function openTab(path: string, isSlow = false) {
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime })
  const node = createTestNode({ conversations: true })
  const handle = node.handle.bind(node)
  let viewer = 'alice'
  let teams: Promise<Response> | undefined
  let reading: Promise<void> = Promise.resolve()
  vi.spyOn(node, 'handle').mockImplementation(async (request) => {
    if (teams !== undefined && new URL(request.url).pathname.includes('/teams/')) return (await teams).clone()
    const response = await handle(request)
    if (new URL(request.url).pathname !== '/api/me') return response
    await reading
    const me = (await response.json()) as Me
    return Response.json({ ...me, account: { ...me.account, id: viewer } })
  })
  const load = () => renderApp({ path, node, keyStore: testKeyStore() })
  let readViewer: () => void = () => undefined
  if (isSlow) reading = new Promise((resolve) => { readViewer = resolve })
  let page = load()
  return {
    user,
    node,
    /** Lets the node say who is signed in, where it was slow to. */
    readViewer: () => act(async () => readViewer()),
    /** From now on the node answers this to every read of a team. */
    answerTeams: (answer: Promise<Response>): void => void (teams = answer),
    signIn: {
      'without a reload': async (account: string): Promise<void> => {
        viewer = account
        await refreshQueries(['me'])
        await pass(DRAWN)
      },
      'with a reload': async (account: string): Promise<void> => {
        viewer = account
        // A reload runs nothing of the page that goes: what the tab keeps stays as it is.
        const kept = { ...window.sessionStorage }
        page.unmount()
        for (const [key, value] of Object.entries(kept)) window.sessionStorage.setItem(key, value as string)
        page = load()
      },
    },
  }
}

const WAYS = ['without a reload', 'with a reload'] as const
const rejectOf = async () => (await openDecide(PROPOSAL)).getByRole('checkbox', { name: /Reject/ })
/** The box to decide has its field for a comment once an option is chosen. */
const fieldOf = () => screen.getByRole('textbox', { name: /^Comment/ })
const chatField = () => screen.findByRole('textbox', { name: 'Message to Lead' })
const everyField = (): string[] => [...document.querySelectorAll('textarea')].map((field) => field.value)

describe.each(WAYS)('after another account signed in on the same tab, %s', (way) => {
  it('has no words and no choice of the first one on a request, and the first one finds both again', async () => {
    const { user, signIn } = openTab(PROPOSAL_OPEN)
    await user.click(await rejectOf())
    await user.type(fieldOf(), WORDS)

    await signIn[way]('bob')
    expect(await rejectOf()).not.toBeChecked()
    expect(everyField().join()).not.toContain(WORDS)
    await user.click(await rejectOf())
    await user.type(fieldOf(), 'Of bob.')

    await signIn[way]('alice')
    expect(await rejectOf()).toBeChecked()
    expect(fieldOf()).toHaveValue(WORDS)

    await signIn[way]('bob')
    expect(await rejectOf()).toBeChecked()
    expect(fieldOf()).toHaveValue('Of bob.')
  })

  it('has no words of the first one in a chat, and the first one finds them again', async () => {
    const { user, signIn } = openTab(CHAT)
    await user.type(await chatField(), WORDS)

    await signIn[way]('bob')
    await waitFor(async () => expect(await chatField()).toHaveValue(''))
    await user.type(await chatField(), 'Of bob.')

    await signIn[way]('alice')
    await waitFor(async () => expect(await chatField()).toHaveValue(WORDS))
  })

  it('has nothing of an answer that the first one gave one by one, and tells the first one that it was not sent', async () => {
    const { user, node, signIn } = openTab('/desk')
    await user.click(await screen.findByRole('button', { name: 'One by one' }))
    const run = within(await screen.findByRole('dialog', { name: 'One by one' }))
    for (let turn = 0; turn < 3 && run.queryByRole('heading', { level: 2, name: PROPOSAL }) === null; turn += 1) await user.click(await run.findByRole('button', { name: /^Skip/ }))
    await user.click(await run.findByRole('button', { name: /Approve/ }))
    await pass(PRESSED)
    expect(await run.findByText(/“Approve”/)).toBeInTheDocument()

    await signIn[way]('bob')
    await screen.findByRole('region', { name: 'Inbox' })
    await waitFor(() => expect(screen.queryByText(/“Approve”/)).not.toBeInTheDocument())
    await pass(HELD)
    expect(screen.queryByText(/was not sent/)).not.toBeInTheDocument()
    expect(node.decisions()).toHaveLength(0)

    await signIn[way]('alice')
    expect(await screen.findByText(new RegExp(`${PROPOSAL}.*was not sent`))).toBeInTheDocument()
  })
})

it('does not offer to send again what the first one could not send in a chat', async () => {
  vi.spyOn(message, 'signMessage').mockRejectedValue(new Error('Declined'))
  const { user, signIn } = openTab(CHAT)
  await user.type(await chatField(), WORDS)
  // The chat itself has a message that can be sent again.
  const offers = () => screen.queryAllByRole('button', { name: 'Send again' }).length
  const before = offers()
  await user.keyboard('{Control>}{Enter}{/Control}')
  await waitFor(() => expect(offers()).toBe(before + 1))
  await signIn['without a reload']('bob')
  expect(await chatField()).toHaveValue('')
  await waitFor(() => expect(offers()).toBe(before))
})

it('forgets the comment of the first one that was signed after another account came', async () => {
  const { user, node, signIn } = openTab(PROPOSAL_OPEN)
  const signWith = envelope.signEnvelope
  let sign: () => void = () => undefined
  const device = new Promise<void>((resolve) => { sign = resolve })
  const signing = vi.spyOn(envelope, 'signEnvelope').mockImplementationOnce(async (...args) => {
    await device
    return signWith(...args)
  })
  await user.click(await rejectOf())
  await user.type(fieldOf(), WORDS)
  await user.click(screen.getByRole('button', { name: /^Decide with/ }))
  await waitFor(() => expect(signing).toHaveBeenCalledOnce())
  await signIn['without a reload']('bob')
  await user.click(await rejectOf())
  await user.type(fieldOf(), 'Of bob.')
  await act(async () => sign())
  expect(fieldOf()).toHaveValue('Of bob.')
  await signIn['without a reload']('alice')
  await waitFor(() => expect(node.decisions()).toHaveLength(1))
  expect(Object.values({ ...window.sessionStorage }).join()).not.toContain(WORDS)
})

it('shows nothing that the node told the first one, whether the node is slow or refuses the second one', async () => {
  const { signIn, answerTeams } = openTab(PROPOSAL_OPEN)
  expect((await screen.findAllByText(PROPOSAL)).length).toBeGreaterThan(0)
  let refuse: () => void = () => undefined
  answerTeams(new Promise((resolve) => { refuse = () => resolve(Response.json({ error: 'Not for this account.' }, { status: 403 })) }))
  await signIn['without a reload']('bob')
  expect(screen.queryByText(PROPOSAL)).not.toBeInTheDocument()
  await act(async () => refuse())
  await pass(HELD)
  expect(screen.queryByText(PROPOSAL)).not.toBeInTheDocument()
})

it('leaves the page as it stands where the same account is read again', async () => {
  const { user, signIn } = openTab(PROPOSAL_OPEN)
  await user.click(await rejectOf())
  const field = fieldOf()
  await user.type(field, WORDS)
  await signIn['without a reload']('alice')
  expect(field).toBeInTheDocument()
  expect(field).toHaveFocus()
})

it('takes away a notice that is up, as its words can name what the first one did', async () => {
  const { user, signIn } = openTab(PROPOSAL_OPEN)
  vi.spyOn(envelope, 'signEnvelope').mockRejectedValue(new Error('Declined'))
  await user.click(await rejectOf())
  await user.click(screen.getByRole('button', { name: /^Decide with/ }))
  const notice = await waitFor(() => {
    const toast = document.querySelector('.toast')
    expect(toast).not.toBeNull()
    return toast as Element
  })
  await signIn['without a reload']('bob')
  expect(notice).not.toBeInTheDocument()
})

it('leaves the page as it stands as the first account is read', async () => {
  const { readViewer } = openTab(PROPOSAL_OPEN, true)
  const frame = await waitFor(() => {
    const main = document.querySelector('main')
    expect(main).not.toBeNull()
    return main as HTMLElement
  })
  await readViewer()
  expect((await screen.findAllByText(PROPOSAL)).length).toBeGreaterThan(0)
  expect(frame).toBeInTheDocument()
})
