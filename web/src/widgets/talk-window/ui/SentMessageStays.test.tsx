import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { OUTBOX_STORAGE_KEY } from '@/entities/outbox'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { FIRST, serializeState, type WindowState } from '../model/windowState'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

const WORDS = 'Please look at the build'
const WINDOW_KEY = 'agency.talk.window.alice'
const LEAD = { org: 'acme', team: 'app', talkWith: 'lead' }
const OPEN_LEAD: WindowState = { ...FIRST, presence: 'open', place: LEAD }
const pathOf = (request: Request): string => new URL(request.url, 'http://mock.local').pathname
const isSend = (request: Request): boolean => request.method === 'POST' && pathOf(request).endsWith('/messages')
const isConversationRead = (request: Request): boolean => request.method === 'GET' && pathOf(request).endsWith('/conversations/lead')

/** A gate a test opens when it wants the node's answer to come. */
function gate() {
  let open: () => void = () => undefined
  const opened = new Promise<void>((resolve) => {
    open = resolve
  })
  return { opened, open }
}

/** The node's answers to a send and to the reads of the conversation, each held until the test lets it through. */
function holdingNode(options: { refuseWith?: string } = {}) {
  const node = createTestNode({ conversations: true, ...(options.refuseWith === undefined ? {} : { refuseMessagesWith: options.refuseWith }) })
  const gates = { send: gate(), reads: gate() }
  const hold = { send: false, reads: false }
  const client = createApiClient(async (request) => {
    if (isSend(request) && hold.send) await gates.send.opened
    if (isConversationRead(request) && hold.reads) await gates.reads.opened
    return node.handle(request)
  })
  return { node, client, hold, answerSend: gates.send.open, answerReads: gates.reads.open }
}

/**
 * Whether the words were on the screen, in the box or in the conversation, at every change of the page from now on: a message that leaves the screen for a moment
 * leaves a `false` here, however short the moment was.
 */
function watchWords(root: HTMLElement, words: string) {
  const seen: boolean[] = []
  const onScreen = (): boolean => [...root.querySelectorAll('textarea')].some((field) => field.value.includes(words)) || [...root.querySelectorAll('.message-text')].some((text) => text.textContent === words)
  const observer = new MutationObserver(() => seen.push(onScreen()))
  return {
    seen,
    start: () => observer.observe(root, { childList: true, subtree: true, characterData: true, attributes: true }),
    stop: () => observer.disconnect(),
  }
}

type Where = { name: string; open: (setup: ReturnType<typeof holdingNode>) => Promise<{ scope: ReturnType<typeof within>; root: HTMLElement }> }

const places: Where[] = [
  {
    name: 'the conversation page',
    open: async ({ node, client }) => {
      renderApp({ path: '/talk/acme/app/lead', node, client, enrolled: true })
      await screen.findByRole('textbox', { name: 'Message to Lead' })
      return { scope: within(document.body), root: document.body }
    },
  },
  {
    name: 'the talk window',
    open: async ({ node, client }) => {
      window.localStorage.setItem(WINDOW_KEY, serializeState(OPEN_LEAD))
      renderApp({ path: '/desk', node, client, enrolled: true })
      const frame = await screen.findByRole('complementary', { name: 'Talk' })
      await within(frame).findByRole('textbox', { name: 'Message to Lead' })
      return { scope: within(frame), root: frame }
    },
  },
]

describe.each(places)('a message sent from $name', ({ open }) => {
  beforeEach(() => {
    window.sessionStorage.clear()
    window.localStorage.removeItem(OUTBOX_STORAGE_KEY)
  })
  afterEach(() => window.localStorage.removeItem(WINDOW_KEY))

  const write = async (scope: ReturnType<typeof within>, user: ReturnType<typeof userEvent.setup>, watch?: ReturnType<typeof watchWords>): Promise<void> => {
    await user.type(await scope.findByRole('textbox', { name: 'Message to Lead' }), WORDS)
    await waitFor(() => expect(scope.getByRole('button', { name: /^Send \(/ })).toBeEnabled())
    // What is watched is what the press does, from the press on: the words are typed in the box before it.
    watch?.start()
    await user.click(scope.getByRole('button', { name: /^Send \(/ }))
  }
  const row = (scope: ReturnType<typeof within>): HTMLElement => {
    const thread = within(scope.getByRole('list', { name: 'Conversation with Lead' }))
    return thread.getByText(WORDS).closest('li') as HTMLElement
  }

  it('is in the conversation at once, marked as being sent, with the box cleared, and stays there until the node answers and its copy is read', async () => {
    const user = userEvent.setup()
    const held = holdingNode()
    held.hold.send = true
    const { scope, root } = await open(held)
    const watch = watchWords(root, WORDS)
    await write(scope, user, watch)
    // Pressed, and the node has not answered: the words are in their place in the conversation, said to be on their way, and the box is empty.
    await waitFor(() => expect(row(scope)).toHaveTextContent('Sending…'))
    expect(scope.getByRole('textbox', { name: 'Message to Lead' })).toHaveValue('')
    expect(held.node.messages()).toHaveLength(0)
    // The node takes it, and the conversation that would hold it is not read yet: it is still there, still on its way.
    held.hold.reads = true
    held.answerSend()
    await waitFor(() => expect(held.node.messages()).toHaveLength(1))
    await waitFor(() => expect(window.localStorage.getItem(OUTBOX_STORAGE_KEY)).toBeNull())
    expect(row(scope)).toHaveTextContent('Sending…')
    expect(scope.getAllByText(WORDS)).toHaveLength(1)
    // The node's copy comes and takes its place: the same words once, the mark of sending gone, and where the node says it stands in its place.
    held.answerReads()
    await waitFor(() => expect(row(scope)).toHaveTextContent('Delivery has not been confirmed yet.'))
    expect(row(scope)).not.toHaveTextContent('Sending…')
    expect(scope.getAllByText(WORDS)).toHaveLength(1)
    watch.stop()
    expect(watch.seen.length).toBeGreaterThan(0)
    expect(watch.seen.every(Boolean)).toBe(true)
  })

  it('stays in its place, with why it did not go and the way to write it again, when the node does not take it', async () => {
    const user = userEvent.setup()
    const held = holdingNode({ refuseWith: 'only the owner writes to its agents' })
    const { scope, root } = await open(held)
    const watch = watchWords(root, WORDS)
    await write(scope, user, watch)
    await waitFor(() => expect(row(scope)).toHaveTextContent('The home node did not accept it: “only the owner writes to its agents”'))
    expect(within(row(scope)).getByRole('button', { name: 'Not sent' })).toBeInTheDocument()
    expect(scope.getByRole('textbox', { name: 'Message to Lead' })).toHaveValue('')
    expect(row(scope)).not.toHaveTextContent('Sending…')
    expect(within(row(scope)).getByRole('button', { name: 'Send again' })).toBeInTheDocument()
    // Giving it up drops it: the conversation no longer holds it, and the box stays as it was.
    const dropped = row(scope)
    watch.stop()
    await user.click(within(row(scope)).getByRole('button', { name: 'Discard' }))
    expect(dropped).not.toBeInTheDocument()
    expect(scope.getByRole('textbox', { name: 'Message to Lead' })).toHaveValue('')
    expect(watch.seen.every(Boolean)).toBe(true)
  })
})
