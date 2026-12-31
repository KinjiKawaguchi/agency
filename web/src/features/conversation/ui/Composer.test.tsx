import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient, SIGN_IN_AGAIN } from '@/api/client'
import { MAX_MESSAGE_CHARACTERS } from '@/shared/messageText'
import { OUTBOX_STORAGE_KEY } from '@/entities/outbox'
import sample from '../../../../../testdata/conversation.client.sample.json' with { type: 'json' }
import { renderApp } from '@/test/render'
import { writeAgain } from '../model/writeAgain'
import { createTestNode } from '@/test/testDevice'

const PATH = '/talk/acme/app/lead'
/** Check the short button label and its explanation separately. */
const expectStopped = (scope: ParentNode, why: string, what = 'Not sent') => waitFor(() => {
  const status = scope.querySelector('.talk-status.is-failed')
  expect(status?.querySelector('button')?.textContent).toBe(what)
  expect(status?.querySelector('[data-slot="info-content"]')).toHaveTextContent(why)
})
const field = () => screen.findByRole('textbox', { name: 'Message to Lead' })
const send = () => screen.getByRole('button', { name: /^Send \(/ })
const sendIsOn = () => waitFor(() => expect(send()).toBeEnabled())
/** Sends what is written. Send stays off until the page has read which devices the org lists, so a click or a key made before that does nothing: it waits for the button first. */
const sendNow = async (user: ReturnType<typeof userEvent.setup>): Promise<void> => {
  await sendIsOn()
  await user.click(send())
}
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const isSend = (request: Request) => request.method === 'POST' && new URL(request.url, 'http://mock.local').pathname.endsWith('/messages')
/** The buttons of a message's row that do something: not the ⓘ, which only shows the rest of its line. */
const actionsOf = (row: HTMLElement): Array<string | null> => within(row).queryAllByRole('button').filter((button) => button.dataset.slot !== 'info').map((button) => button.textContent)

describe('writing to an agent', () => {
  beforeEach(() => window.sessionStorage.clear())

  it('has the microphone and the send as icon buttons beside the field, and no line about keys or about voice under it', async () => {
    renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
    const box = await field()
    expect(send()).toHaveAttribute('title', expect.stringMatching(/^Send \((⌘|Ctrl) Enter\)$/))
    expect(send().closest('[data-slot="write-box"]')).toContainElement(box)
    expect(screen.queryByText(/Enter sends/)).not.toBeInTheDocument()
    expect(screen.queryByText(/voice/i)).not.toBeInTheDocument()
  })

  it.each([
    ['MacIntel', 'Send (⌘ Enter)'],
    ['iPhone', 'Send (⌘ Enter)'],
    ['Win32', 'Send (Ctrl Enter)'],
    ['Linux x86_64', 'Send (Ctrl Enter)'],
  ])('names the key that sends in the send button, from the machine (%s)', async (platform, name) => {
    const spy = vi.spyOn(window.navigator, 'platform', 'get').mockReturnValue(platform)
    renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
    await field()
    expect(send()).toHaveAccessibleName(name)
    expect(send()).toHaveAttribute('title', name)
    spy.mockRestore()
  })

  it('says how many characters it holds only from 3,600, quiet, and turns red with the send off only past the most', async () => {
    renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
    const box = await field()
    const count = () => document.querySelector('.talk-count')
    fireEvent.change(box, { target: { value: 'a'.repeat(3_599) } })
    expect(count()).toBeNull()
    fireEvent.change(box, { target: { value: 'a'.repeat(3_600) } })
    expect(count()).toHaveTextContent('400 characters left')
    expect(count()).not.toHaveClass('is-over')
    await sendIsOn()
    fireEvent.change(box, { target: { value: 'a'.repeat(MAX_MESSAGE_CHARACTERS) } })
    expect(count()).toHaveTextContent('0 characters left')
    expect(count()).not.toHaveClass('is-over')
    expect(send()).toBeEnabled()
    fireEvent.change(box, { target: { value: 'a'.repeat(MAX_MESSAGE_CHARACTERS + 1) } })
    expect(count()).toBeNull()
    expect(within(box.closest('form')!).getByRole('alert')).toHaveTextContent('Remove 1 character')
    expect(send()).toBeDisabled()
  })

  it('says a half of a surrogate pair is a character that cannot be sent, with the sentence of a hidden one, and sends nothing', async () => {
    const node = createTestNode({ conversations: true })
    renderApp({ path: PATH, node, enrolled: true })
    const box = await field()
    fireEvent.change(box, { target: { value: 'ok \uD800' } })
    expect(await within(box.closest('form')!).findByRole('alert')).toHaveTextContent('A character here cannot be sent. This message holds a character that cannot be sent: a control character or one that hides or reorders text.')
    expect(box).toHaveAttribute('aria-invalid', 'true')
    expect(send()).toBeDisabled()
    fireEvent.change(box, { target: { value: 'ok \u{1F44D}' } })
    await waitFor(() => expect(within(box.closest('form')!).queryByRole('alert')).not.toBeInTheDocument())
    expect(box).not.toHaveAttribute('aria-invalid', 'true')
    await sendIsOn()
    expect(node.messages()).toHaveLength(0)
  })

  it('removes just the hidden characters and leaves the cleaned draft for review', async () => {
    const node = createTestNode({ conversations: true })
    renderApp({ path: PATH, node, enrolled: true })
    const box = await field()
    fireEvent.change(box, { target: { value: 'ok\t?\u202e\uD800\n👍' } })
    await userEvent.setup().click(screen.getByRole('button', { name: 'Remove them' }))
    expect(box).toHaveValue('ok\t?\n👍')
    await sendIsOn()
    expect(node.messages()).toHaveLength(0)
  })

  it('sends a refused message as a fresh signature without removing the current draft', async () => {
    const node = createTestNode({ conversations: true })
    renderApp({ path: PATH, node, enrolled: true })
    const user = userEvent.setup()
    await user.type(await field(), 'my draft')
    await sendIsOn()
    const row = screen.getByText('Who is on call?').closest('li') as HTMLElement
    await user.click(within(row).getByRole('button', { name: 'Send again' }))
    await waitFor(() => expect(node.messages()).toHaveLength(1))
    expect(node.messages()[0]?.body.text).toBe('Who is on call?')
    expect(node.messages()[0]?.body.id).not.toBe(sample.entries.find((one) => one.text === 'Who is on call?')?.id)
    expect(await field()).toHaveValue('my draft')
  })

  it('signs what is written as a message to the agent by its target and keeps it until the node has it, then shows it in the conversation as the node says', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ conversations: true })
    renderApp({ path: PATH, node, enrolled: true })
    await user.type(await field(), '  Where are we on the pull request?  ')
    await sendNow(user)
    await waitFor(() => expect(node.messages()).toHaveLength(1))
    const [sent] = node.messages()
    expect(sent?.body).toMatchObject({ org: 'acme', team: 'app', to: 'lead', text: 'Where are we on the pull request?' })
    expect(sent?.body.id).toMatch(/^[0-9a-f]{32}$/)
    expect(sent?.body).not.toHaveProperty('inReplyTo')
    const mine = await within(screen.getByRole('list', { name: 'Conversation with Lead' })).findByText('Where are we on the pull request?')
    await waitFor(() => expect(mine.closest('li')).toHaveTextContent('Delivery has not been confirmed yet.'))
    expect(await field()).toHaveValue('')
  })

  it('sends with Cmd or Ctrl and Enter, never with a plain Enter, and never with the Enter that confirms a conversion', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ conversations: true })
    renderApp({ path: PATH, node, enrolled: true })
    const box = await field()
    await user.type(box, 'one')
    // Send is on before the plain Enter, or the Enter would be refused for that and not for being plain.
    await sendIsOn()
    await user.type(box, '{Enter}two')
    expect(box).toHaveValue('one\ntwo')
    expect(node.messages()).toHaveLength(0)
    // A key event inside a composition is the Enter of a conversion, whatever else is pressed.
    fireEvent.keyDown(box, { key: 'Enter', ctrlKey: true, isComposing: true })
    fireEvent.keyDown(box, { key: 'Enter', ctrlKey: true, keyCode: 229 })
    // A send that was wrongly started shows at once: the button says it is signing and is disabled, whatever the signing takes after that.
    expect(send()).toBeEnabled()
    await act(async () => new Promise((resolve) => setTimeout(resolve, 100)))
    expect(node.messages()).toHaveLength(0)
    expect(box).toHaveValue('one\ntwo')
    await user.keyboard('{Control>}{Enter}{/Control}')
    await waitFor(() => expect(node.messages()).toHaveLength(1))
    expect(node.messages()[0]?.body.text).toBe('one\ntwo')
    await user.type(await field(), 'three')
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await waitFor(() => expect(node.messages()).toHaveLength(2))
  })

  it('sends with the same key from every control of the box, once for a key held down, and from nothing outside it', async () => {
    const node = createTestNode({ conversations: true })
    const user = userEvent.setup()
    renderApp({ path: PATH, node, enrolled: true })
    await user.type(await field(), 'one')
    await sendIsOn()
    const press = { key: 'Enter', ctrlKey: true }
    fireEvent.keyDown(document.body, press)
    fireEvent.keyDown(document.querySelector('form.talk-composer') as HTMLElement, press)
    // The button's name changes while a message is signed.
    const button = send()
    fireEvent.keyDown(button, { ...press, repeat: true })
    expect(button).toBeEnabled()
    fireEvent.keyDown(button, press)
    fireEvent.keyDown(button, press)
    fireEvent.keyDown(button, { ...press, repeat: true })
    await waitFor(() => expect(node.messages()).toHaveLength(1))
    await act(async () => new Promise((resolve) => setTimeout(resolve, 100)))
    expect(node.messages().map((one) => one.body.text)).toEqual(['one'])
  })

  it('refuses what the node and the harness would refuse, before anything is signed, and says why', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ conversations: true })
    renderApp({ path: PATH, node, enrolled: true })
    const box = await field()
    expect(send()).toBeDisabled()
    await user.type(box, 'hello')
    await sendIsOn()
    await user.clear(box)
    fireEvent.change(box, { target: { value: `abc${String.fromCharCode(0x202e)}def` } })
    expect(await screen.findByText('A character here cannot be sent.')).toBeInTheDocument()
    expect(send()).toBeDisabled()
    fireEvent.change(box, { target: { value: 'a'.repeat(MAX_MESSAGE_CHARACTERS + 1) } })
    expect(await screen.findByText('A message is at most 4,000 characters.')).toBeInTheDocument()
    expect(send()).toBeDisabled()
    fireEvent.change(box, { target: { value: 'a'.repeat(MAX_MESSAGE_CHARACTERS) } })
    expect(send()).toBeEnabled()
    expect(node.messages()).toHaveLength(0)
  })

  it('keeps what is written for the conversation across a reload, and not for another', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ conversations: true })
    const first = renderApp({ path: PATH, node, enrolled: true })
    await user.type(await field(), 'half a thought')
    first.unmount()
    renderApp({ path: PATH, node, enrolled: true })
    expect(await field()).toHaveValue('half a thought')
  })

  it('keeps a message the node did not take and tries again, saying it is being sent and nothing of a failure, in the conversation and not in the tray, while it is on its way', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ conversations: true })
    let sends = 0
    const client = createApiClient(async (request) => {
      if (isSend(request)) {
        sends += 1
        return json({ error: 'The node could not keep it.' }, 503)
      }
      return node.handle(request)
    })
    renderApp({ path: PATH, node, client, enrolled: true })
    await user.type(await field(), 'Please pause the deploy.')
    await sendNow(user)
    const mine = await within(screen.getByRole('list', { name: 'Conversation with Lead' })).findByText('Please pause the deploy.')
    await waitFor(() => expect(sends).toBeGreaterThanOrEqual(1))
    await waitFor(() => expect(JSON.parse(window.localStorage.getItem(OUTBOX_STORAGE_KEY) ?? '[]')[0]).toMatchObject({ phase: 'retrying' }))
    expect(mine.closest('li')).toHaveTextContent('Not sent yet')
    expect(mine.closest('li')).not.toHaveTextContent(/Not sent(?! yet)|Next try/)
    expect(actionsOf(mine.closest('li') as HTMLElement)).toEqual([])
    expect(screen.queryByRole('region', { name: 'Sending messages' })).not.toBeInTheDocument()
    expect(node.messages()).toHaveLength(0)
  })

  it('offers sign-in beside a paused message and above the field, keeping the pending signature', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ conversations: true })
    let expired = false
    const client = createApiClient(async (request) => {
      if (expired) return json({ error: SIGN_IN_AGAIN }, 401)
      if (isSend(request)) throw new TypeError('Failed to fetch')
      return node.handle(request)
    }, undefined, { confirmAfterMs: 0 })
    renderApp({ path: PATH, node, client, enrolled: true })
    const box = await field()
    await user.type(box, 'Only send once')
    await sendNow(user)
    await waitFor(() => expect(window.localStorage.getItem(OUTBOX_STORAGE_KEY)).toContain('retrying'))
    expired = true
    await act(async () => { await client.me().catch(() => undefined) })
    const row = screen.getByText('Only send once').closest('li') as HTMLElement
    expect(await within(row).findByRole('button', { name: 'Sign in' })).toBeEnabled()
    expect(within(box.closest('form')!).getByRole('button', { name: 'Sign in' })).toBeEnabled()
    expect(send()).toBeDisabled()
    expect(window.localStorage.getItem(OUTBOX_STORAGE_KEY)).toContain('Only send once')
  })

  it('takes any 2xx as taken, also an outcome this page does not know', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ conversations: true })
    let sends = 0
    const client = createApiClient(async (request) => {
      if (!isSend(request)) return node.handle(request)
      sends += 1
      return json({ outcome: 'teleported' }, 200)
    })
    renderApp({ path: PATH, node, client, enrolled: true })
    await user.type(await field(), 'Hello there')
    await sendNow(user)
    // The tray is empty before the message is signed and kept, and again once it is taken: wait for the send itself, or the next lines can run before the message has left the field.
    await waitFor(() => expect(sends).toBe(1))
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Sending messages' })).not.toBeInTheDocument())
    expect(await field()).toHaveValue('')
    expect(screen.queryByText('Not sent')).not.toBeInTheDocument()
  })

  it('treats the node’s limit on waiting messages (503 with Retry-After) as a moment to wait: it is kept and tried again after the wait, with no error', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ conversations: true })
    let sends = 0
    const client = createApiClient(async (request) => {
      if (!isSend(request)) return node.handle(request)
      sends += 1
      return sends === 1 ? new Response(JSON.stringify({ error: 'too many messages wait for this team' }), { status: 503, headers: { 'content-type': 'application/json', 'retry-after': '5' } }) : node.handle(request)
    })
    renderApp({ path: PATH, node, client, enrolled: true })
    await user.type(await field(), 'One more')
    await sendNow(user)
    const inThread = within(screen.getByRole('list', { name: 'Conversation with Lead' }))
    const mine = await inThread.findByText('One more')
    await waitFor(() => expect(JSON.parse(window.localStorage.getItem(OUTBOX_STORAGE_KEY) ?? '[]')[0]).toMatchObject({ phase: 'retrying' }))
    expect(screen.queryByRole('region', { name: 'Sending messages' })).not.toBeInTheDocument()
    expect(mine.closest('li')).not.toHaveTextContent(/Not sent(?! yet)|Next try/)
    expect(screen.queryByText('Not sent')).not.toBeInTheDocument()
    const kept = JSON.parse(window.localStorage.getItem(OUTBOX_STORAGE_KEY) ?? '[]') as Array<{ nextAt: string }>
    expect(Date.parse(kept[0]?.nextAt ?? '') - Date.now()).toBeGreaterThanOrEqual(4_000)
    expect(await field()).toHaveValue('')
  })

  it('makes no call for conversations or messages to a node that does not list the capability', async () => {
    const node = createTestNode({})
    const paths: string[] = []
    const client = createApiClient(async (request) => {
      paths.push(`${request.method} ${new URL(request.url, 'http://mock.local').pathname}`)
      return node.handle(request)
    })
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByText('This node does not offer conversations with agents.')).toBeInTheDocument()
    expect(screen.queryByRole('textbox', { name: 'Message to Lead' })).not.toBeInTheDocument()
    expect(paths.filter((path) => /conversations|messages/.test(path))).toEqual([])
  })

  it('stops for a refusal with the node’s reason, told in the conversation, where it is sent again or discarded, and nowhere else', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ conversations: true, refuseMessagesWith: 'only the owner of this team writes to its agents' })
    renderApp({ path: PATH, node, enrolled: true })
    await user.type(await field(), 'Please look at #12')
    await sendNow(user)
    const row = (await within(screen.getByRole('list', { name: 'Conversation with Lead' })).findByText('Please look at #12')).closest('li') as HTMLElement
    await expectStopped(row, 'The home node did not accept it: “only the owner of this team writes to its agents”')
    expect(await field()).toHaveValue('')
    // No other part of the page tells it: the buttons are the conversation's.
    expect(screen.queryByRole('region', { name: 'Sending messages' })).not.toBeInTheDocument()
    expect(within(row).getByRole('button', { name: 'Send again' })).toBeInTheDocument()
    await user.click(within(row).getByRole('button', { name: 'Discard' }))
    expect(row).not.toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Sending messages' })).not.toBeInTheDocument()
  })

  it('shows the reason of a refusal as the node said it, with each character that reorders text as ?, in the conversation', async () => {
    const user = userEvent.setup()
    const rlo = String.fromCharCode(0x202e)
    const node = createTestNode({ conversations: true, refuseMessagesWith: `only the ${rlo}owner writes` })
    renderApp({ path: PATH, node, enrolled: true })
    await user.type(await field(), 'Hello')
    await sendNow(user)
    await expectStopped(document, 'The home node did not accept it: “only the ?owner writes')
    expect(document.body.textContent ?? '').not.toContain(rlo)
  })

  it('says only that the message could not be signed when the browser fails to sign with its key', async () => {
    renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
    await userEvent.type(await field(), 'Try again')
    const send = screen.getByRole('button', { name: /^Send \(/ })
    await waitFor(() => expect(send).toBeEnabled())
    const signing = vi.spyOn(crypto.subtle, 'sign').mockRejectedValue(new DOMException('no', 'OperationError'))
    try {
      await userEvent.click(send)
      const alert = await within((await field()).closest('form')!).findByRole('alert')
      expect(alert).toHaveTextContent('Could not sign the message')
      expect(alert).not.toHaveTextContent('cannot be reached')
    } finally {
      signing.mockRestore()
    }
  })

  it('drops a discarded message and leaves what has been written since as it is', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ conversations: true, refuseMessagesWith: 'refused' })
    renderApp({ path: PATH, node, enrolled: true })
    await user.type(await field(), 'first')
    await sendNow(user)
    await expectStopped(document, 'The home node did not accept it: “refused”')
    await user.type(await field(), 'second')
    const row = (await within(screen.getByRole('list', { name: 'Conversation with Lead' })).findByText('first')).closest('li') as HTMLElement
    await user.click(within(row).getByRole('button', { name: 'Discard' }))
    expect(row).not.toBeInTheDocument()
    expect(await field()).toHaveValue('second')
  })

  describe('a message the node holds as expired or refused', () => {
    const rowOf = async (words: string): Promise<HTMLElement> => (await within(await screen.findByRole('list', { name: 'Conversation with Lead' })).findByText(words)).closest('li') as HTMLElement

    it('keeps its line as the record and offers to write it again, which puts its words back in the box as a new message and sends nothing', async () => {
      const user = userEvent.setup()
      const node = createTestNode({ conversations: true })
      renderApp({ path: PATH, node, enrolled: true })
      const expired = await rowOf('Stop the release.')
      expect(expired).toHaveTextContent('Not delivered. It expired before the agent took it.')
      await user.click(within(expired).getByRole('button', { name: 'Write again' }))
      expect(await field()).toHaveValue('Stop the release.')
      expect(await field()).toHaveFocus()
      expect(expired).toHaveTextContent('Not delivered. It expired before the agent took it.')
      expect(within(expired).queryByRole('button', { name: 'Discard' })).not.toBeInTheDocument()
      expect(node.messages()).toHaveLength(0)
    })

    it('puts the words of an expired one in front of what has been written since', async () => {
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      const expired = await rowOf('Stop the release.')
      await user.type(await field(), 'and another thing')
      await user.click(within(expired).getByRole('button', { name: 'Write again' }))
      expect(await field()).toHaveValue('Stop the release.\n\nand another thing')
    })

    it('leaves a refused one in the thread as it is: the node refused it for good, so sending again makes another message', async () => {
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      const refused = await rowOf('Who is on call?')
      expect(refused).toHaveTextContent('Not delivered. The team’s node did not take it.')
      expect(refused).not.toHaveTextContent('this device cannot write to agents')
      expect(actionsOf(refused)).toEqual(['Send again'])
    })

    it('puts the words in the box of their own conversation only', async () => {
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await field()
      const isTaken = (talk: { team: string; talkWith: string; text: string }): boolean | undefined => {
        let said: boolean | undefined
        act(() => { said = writeAgain({ org: 'acme', ...talk }) })
        return said
      }
      expect(isTaken({ team: 'app', talkWith: 'someone-else', text: 'for another agent' })).toBe(false)
      expect(isTaken({ team: 'web', talkWith: 'lead', text: 'for another team' })).toBe(false)
      expect(await field()).toHaveValue('')
      expect(isTaken({ team: 'app', talkWith: 'lead', text: 'for this one' })).toBe(true)
      expect(await field()).toHaveValue('for this one')
    })

    it('offers nothing on a message that is waiting or delivered', async () => {
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      const delivered = await rowOf('Where are we on the sign-in page?')
      expect(actionsOf(delivered)).toEqual([])
      const waiting = await rowOf('Send me the link when it is up.')
      expect(actionsOf(waiting)).toEqual([])
    })

    it('says it in Japanese with one word, 書き直す', async () => {
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true, locale: 'ja' })
      const row = (await within(await screen.findByRole('list', { name: 'Leadとのチャット' })).findByText('Stop the release.')).closest('li') as HTMLElement
      await user.click(within(row).getByRole('button', { name: '書き直す' }))
      expect(await screen.findByRole('textbox', { name: 'Leadへのメッセージ' })).toHaveValue('Stop the release.')
    })
  })

  describe('a message whose sending stopped, in the conversation', () => {
    const stopped = async (user: ReturnType<typeof userEvent.setup>, node = createTestNode({ conversations: true, refuseMessagesWith: 'only the owner writes to its agents' })) => {
      renderApp({ path: PATH, node, enrolled: true })
      await user.type(await field(), 'Please look at #12')
      await sendNow(user)
      const thread = within(screen.getByRole('list', { name: 'Conversation with Lead' }))
      const row = (await thread.findByText('Please look at #12')).closest('li') as HTMLElement
      await expectStopped(row, 'The home node did not accept it: “only the owner writes to its agents”')
      return { row, node }
    }

    it('says why and offers to send it again or discard it, where the message is', async () => {
      const user = userEvent.setup()
      const { row } = await stopped(user)
      expect(within(row).getByRole('button', { name: 'Send again' })).toBeInTheDocument()
      expect(within(row).getByRole('button', { name: 'Discard' })).toBeInTheDocument()
    })

    it('drops the message and its words when it is discarded there', async () => {
      const user = userEvent.setup()
      const { row } = await stopped(user)
      await user.click(within(row).getByRole('button', { name: 'Discard' }))
      expect(await field()).toHaveValue('')
      expect(window.localStorage.getItem(OUTBOX_STORAGE_KEY)).toBeNull()
      expect(row).not.toBeInTheDocument()
    })

    it('sends the same signed message again from there, and shows it as the node says once taken', async () => {
      const user = userEvent.setup()
      let isRefusing = true
      const node = createTestNode({ conversations: true })
      const bodies: string[] = []
      const client = createApiClient(async (request) => {
        if (!isSend(request)) return node.handle(request)
        bodies.push(await request.clone().text())
        return isRefusing ? json({ error: 'not now' }, 403) : node.handle(request)
      })
      renderApp({ path: PATH, node, client, enrolled: true })
      await user.type(await field(), 'Once more')
      await sendNow(user)
      const row = (await within(screen.getByRole('list', { name: 'Conversation with Lead' })).findByText('Once more')).closest('li') as HTMLElement
      await expectStopped(row, 'The node does not allow this.')
      isRefusing = false
      await user.click(within(row).getByRole('button', { name: 'Send again' }))
      await waitFor(() => expect(node.messages()).toHaveLength(1))
      expect(new Set(bodies).size).toBe(1)
    })

    it('stops saying it did not go once it is sent again in the conversation', async () => {
      const user = userEvent.setup()
      let isRefusing = true
      const node = createTestNode({ conversations: true })
      const client = createApiClient(async (request) => (isSend(request) && isRefusing ? json({ error: 'not now' }, 403) : node.handle(request)))
      renderApp({ path: PATH, node, client, enrolled: true })
      await user.type(await field(), 'Once more')
      await sendNow(user)
      const row = (await within(screen.getByRole('list', { name: 'Conversation with Lead' })).findByText('Once more')).closest('li') as HTMLElement
      await expectStopped(row, 'The node does not allow this.')
      isRefusing = false
      await user.click(within(row).getByRole('button', { name: 'Send again' }))
      await waitFor(() => expect(within(row).queryByRole('button', { name: 'Not sent' })).toBeNull())
    })

    it('gives the row of the message its own anchor in the conversation', async () => {
      const user = userEvent.setup()
      const { row } = await stopped(user)
      expect(row.id).toMatch(/^sent-[0-9a-f]{32}$/)
    })

    it('says it in Japanese', async () => {
      const user = userEvent.setup()
      const node = createTestNode({ conversations: true, refuseMessagesWith: 'only the owner writes to its agents' })
      renderApp({ path: PATH, node, enrolled: true, locale: 'ja' })
      await user.type(await screen.findByRole('textbox', { name: 'Leadへのメッセージ' }), 'お願いします')
      await waitFor(() => expect(screen.getByRole('button', { name: /^送る/ })).toBeEnabled())
      await user.click(screen.getByRole('button', { name: /^送る/ }))
      const row = (await within(screen.getByRole('list', { name: 'Leadとのチャット' })).findByText('お願いします')).closest('li') as HTMLElement
      await waitFor(() => expect(within(row).getByRole('button', { name: 'もう一度送る' })).toBeInTheDocument())
      expect(within(row).getByRole('button', { name: '破棄' })).toBeInTheDocument()
      expect(row).toHaveTextContent('送れませんでした')
      expect(screen.queryByRole('region', { name: '送信中のメッセージ' })).not.toBeInTheDocument()
    })
  })

  describe('with two agents', () => {
    const other = { ...sample, talkWith: 'swe-1', label: 'SWE 1', entries: [] }
    const node = () => createTestNode({ conversations: true, conversationAnswers: { conversations: [sample, other] } })

    it('keeps what is written for one agent out of the field of another', async () => {
      const user = userEvent.setup()
      const first = renderApp({ path: PATH, node: node(), enrolled: true })
      await user.type(await field(), 'for the lead')
      first.unmount()
      renderApp({ path: '/talk/acme/app/swe-1', node: node(), enrolled: true })
      expect(await screen.findByRole('textbox', { name: 'Message to SWE 1' })).toHaveValue('')
    })

    it('shows a kept message in the conversation of its own agent only', async () => {
      const id = 'abababababababababababababababab'
      const signed = { body: { id, org: 'acme', team: 'app', to: 'swe-1', text: 'for the other one', account: 'alice', at: '2026-11-29T12:00:00Z' }, signer: 'x', signature: 'sig' }
      window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify([{ kind: 'message', id, org: 'acme', team: 'app', itemKey: `message:acme:app:${id}`, itemTitle: 'Message to SWE 1', text: 'for the other one', draft: { text: 'for the other one', choice: null }, signed, talkWith: 'swe-1', agentLabel: 'SWE 1', createdAt: '2026-11-29T12:00:00Z', attempts: 1, phase: 'failed', reason: 'refused' }]))
      renderApp({ path: PATH, node: node(), enrolled: true })
      const thread = within(await screen.findByRole('list', { name: 'Conversation with Lead' }))
      expect(await thread.findByText('Where are we on the sign-in page?')).toBeInTheDocument()
      expect(thread.queryByText('for the other one')).not.toBeInTheDocument()
      window.localStorage.removeItem(OUTBOX_STORAGE_KEY)
    })
  })

  describe('a message the home node has not taken in an hour', () => {
    const hours = (count: number): string => new Date(Date.now() - count * 3_600_000).toISOString()
    const keep = (createdAt: string): void => {
      // An id the node's conversation does not have: the conversation shows a kept message until the node has it.
      const id = 'c0c1c2c3c4c5c6c7c8c9cacbcccdcecf'
      const signed = { body: { id, org: 'acme', team: 'app', to: 'lead', text: 'Please pause the deploy.', account: 'alice', at: createdAt }, signer: 'x', signature: 'sig' }
      window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify([{ kind: 'message', id, org: 'acme', team: 'app', itemKey: `message:acme:app:${id}`, itemTitle: 'Message to Lead', text: 'Please pause the deploy.', draft: { text: 'Please pause the deploy.', choice: null }, signed, talkWith: 'lead', agentLabel: 'Lead', createdAt, attempts: 5, phase: 'retrying', nextAt: new Date(Date.now() - 1000).toISOString(), reason: 'Failed to fetch' }]))
    }
    const down = (options: Parameters<typeof createTestNode>[0] = {}) => {
      const node = createTestNode({ conversations: true, ...options })
      return { node, client: createApiClient(async (request) => (isSend(request) ? Promise.reject(new TypeError('Failed to fetch')) : node.handle(request))) }
    }
    afterEach(() => window.localStorage.removeItem(OUTBOX_STORAGE_KEY))

    it('gives the words of an unsent message back to the composer after an hour', async () => {
      keep(hours(2))
      const { node, client } = down()
      renderApp({ path: PATH, node, client, enrolled: true })
      const row = (await within(await screen.findByRole('list', { name: 'Conversation with Lead' })).findByText('Please pause the deploy.')).closest('li') as HTMLElement
      await expectStopped(row, 'The message’s one-hour sending window has ended.')
      expect(screen.queryByRole('region', { name: 'Sending messages' })).not.toBeInTheDocument()
      expect(JSON.parse(window.localStorage.getItem(OUTBOX_STORAGE_KEY) ?? '[]')[0]).toMatchObject({ phase: 'failed', isUnreachable: true })
      expect(within(row).queryByRole('button', { name: 'Send again' })).not.toBeInTheDocument()
      await userEvent.click(within(row).getByRole('button', { name: 'Write again' }))
      expect(screen.getByRole('textbox')).toHaveValue('Please pause the deploy.')
      expect(window.localStorage.getItem(OUTBOX_STORAGE_KEY)).toBeNull()
    })

    it('puts its words in front of what has been written since, and drops them when it is discarded', async () => {
      const user = userEvent.setup()
      const rowOf = async () => (await within(await screen.findByRole('list', { name: 'Conversation with Lead' })).findByText('Please pause the deploy.')).closest('li') as HTMLElement
      keep(hours(2))
      const again = renderApp({ path: PATH, ...down(), enrolled: true })
      await user.type(await field(), 'second')
      await user.click(await within(await rowOf()).findByRole('button', { name: 'Write again' }))
      expect(await field()).toHaveValue('Please pause the deploy.\n\nsecond')
      await user.clear(await field())
      again.unmount()
      keep(hours(2))
      renderApp({ path: PATH, ...down(), enrolled: true })
      const row = await rowOf()
      await user.click(await within(row).findByRole('button', { name: 'Discard' }))
      expect(row).not.toBeInTheDocument()
      expect(await field()).toHaveValue('')
      expect(window.localStorage.getItem(OUTBOX_STORAGE_KEY)).toBeNull()
    })

    it('keeps the words where they are when the team takes no message, since no box would take them', async () => {
      keep(hours(2))
      const agent = { org: 'acme', team: 'app', teamLabel: 'App', talkWith: 'lead', label: 'Lead', isAwaitingReply: false, takesCustody: ['hardware'] }
      renderApp({ path: PATH, ...down({ conversationAnswers: { list: { agents: [agent], unavailable: [] } } }), enrolled: true })
      const row = (await within(await screen.findByRole('list', { name: 'Conversation with Lead' })).findByText('Please pause the deploy.')).closest('li') as HTMLElement
      expect(await screen.findByRole('note')).toHaveTextContent('Use the iPhone or Mac app')
      expect(await within(row).findByRole('button', { name: 'Write again' })).toBeDisabled()
      expect(within(row).getByRole('button', { name: 'Discard' })).toBeEnabled()
    })

    it('says it in Japanese as the owner words it', async () => {
      keep(hours(2))
      const { node, client } = down()
      renderApp({ path: PATH, node, client, enrolled: true, locale: 'ja' })
      const row = (await within(await screen.findByRole('list', { name: 'Leadとのチャット' })).findByText('Please pause the deploy.')).closest('li') as HTMLElement
      await expectStopped(row, 'メッセージの送信期限の1時間を過ぎました。', '送れませんでした')
    })

    it('does not say the home node cannot be reached of a message that is still in its hour', async () => {
      keep(hours(0.5))
      const { node, client } = down()
      renderApp({ path: PATH, node, client, enrolled: true })
      const row = (await within(await screen.findByRole('list', { name: 'Conversation with Lead' })).findByText('Please pause the deploy.')).closest('li') as HTMLElement
      await waitFor(() => expect(JSON.parse(window.localStorage.getItem(OUTBOX_STORAGE_KEY) ?? '[]')[0]).toMatchObject({ phase: 'retrying', attempts: 6 }))
      expect(row).not.toHaveTextContent(/sending window has ended/)
    })
  })

  it('shows a kept message once the node has it in the conversation, and not a second time from the outbox', async () => {
    const id = 'a0b1c2d3e4f5061728394a5b6c7d8e9f'
    const signed = { body: { id, org: 'acme', team: 'app', to: 'lead', text: 'Where are we on the sign-in page?', account: 'alice', at: '2026-11-29T12:00:00Z' }, signer: 'x', signature: 'sig' }
    window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify([{ kind: 'message', id, org: 'acme', team: 'app', itemKey: `message:acme:app:${id}`, itemTitle: 'Message to Lead', text: 'Where are we on the sign-in page?', draft: { text: 'Where are we on the sign-in page?', choice: null }, signed, talkWith: 'lead', agentLabel: 'Lead', createdAt: '2026-11-29T12:00:00Z', attempts: 1, phase: 'failed', reason: 'refused' }]))
    renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
    const thread = within(await screen.findByRole('list', { name: 'Conversation with Lead' }))
    expect(await thread.findAllByText('Where are we on the sign-in page?')).toHaveLength(1)
    window.localStorage.removeItem(OUTBOX_STORAGE_KEY)
  })

  describe('where this device keeps its key', () => {
    const lead = (takesCustody?: readonly string[]) => ({
      org: 'acme', team: 'app', teamLabel: 'App', talkWith: 'lead', label: 'Lead', isAwaitingReply: false,
      ...(takesCustody === undefined ? {} : { takesCustody }),
    })
    const listing = (...agents: unknown[]) => ({ conversationAnswers: { list: { agents, unavailable: [] } } })

    it('names what the team takes, before anything is typed, when this device’s key is not one of them: a device that said nothing counts as a file', async () => {
      renderApp({ path: PATH, node: createTestNode({ conversations: true, ...listing(lead(['hardware'])) }), enrolled: true })
      expect(await screen.findByRole('note')).toHaveTextContent('Use the iPhone or Mac app to write to agents on App.')
      expect(screen.queryByRole('textbox', { name: 'Message to Lead' })).not.toBeInTheDocument()
    })

    it('names every custody the team takes', async () => {
      renderApp({ path: PATH, node: createTestNode({ conversations: true, ...listing(lead(['hardware', 'browser'])) }), enrolled: true })
      expect(await screen.findByRole('note')).toHaveTextContent('only from a key kept in hardware or a browser profile. This device’s key is kept in a file')
    })

    it('says nothing when the team takes this device’s custody', async () => {
      renderApp({ path: PATH, node: createTestNode({ conversations: true, deviceCustody: 'browser', ...listing(lead(['browser'])) }), enrolled: true })
      await field()
      await waitFor(() => expect(screen.getByRole('button', { name: /^Send \(/ })).toBeInTheDocument())
      expect(screen.queryByRole('note')).not.toBeInTheDocument()
    })

    it('takes the custodies of this agent’s team and not of another team’s agent with the same target', async () => {
      const elsewhere = { ...lead(['file']), team: 'web' }
      renderApp({ path: PATH, node: createTestNode({ conversations: true, ...listing(elsewhere, lead(['hardware'])) }), enrolled: true })
      expect(await screen.findByRole('note')).toHaveTextContent('only accepts messages from apps that keep their key in hardware.')
    })

    it('says nothing for a hardware key when the list has no word of the agent', async () => {
      renderApp({ path: PATH, node: createTestNode({ conversations: true, deviceCustody: 'hardware', ...listing() }), enrolled: true })
      await field()
      await waitFor(() => expect(screen.getByRole('button', { name: /^Send \(/ })).toBeInTheDocument())
      expect(screen.queryByRole('note')).not.toBeInTheDocument()
    })

    it('says nothing for a key kept in hardware', async () => {
      renderApp({ path: PATH, node: createTestNode({ conversations: true, deviceCustody: 'hardware' }), enrolled: true })
      await field()
      await waitFor(() => expect(screen.getByRole('button', { name: /^Send \(/ })).toBeInTheDocument())
      expect(screen.queryByRole('note')).not.toBeInTheDocument()
    })

    it('says that messages to the team are off when the node names no custody it takes, whatever the device’s key is kept in', async () => {
      renderApp({ path: PATH, node: createTestNode({ conversations: true, deviceCustody: 'hardware', ...listing(lead()) }), enrolled: true })
      expect(await screen.findByRole('note')).toHaveTextContent('You can’t send messages to agents on App right now.')
    })

    it('says the general thing for a key that is not in hardware when the list has no word of the agent', async () => {
      renderApp({ path: PATH, node: createTestNode({ conversations: true, ...listing() }), enrolled: true })
      expect(await screen.findByRole('note')).toHaveTextContent('This device keeps its key in a file.')
    })

    it('says the general thing for a browser key when the list has no word of the agent', async () => {
      renderApp({ path: PATH, node: createTestNode({ conversations: true, deviceCustody: 'browser', ...listing() }), enrolled: true })
      expect(await screen.findByRole('note')).toHaveTextContent('This browser keeps its key in its profile.')
    })

    it('still lets the owner write: the note warns, it does not stop', async () => {
      const user = userEvent.setup()
      const node = createTestNode({ conversations: true, ...listing() })
      renderApp({ path: PATH, node, enrolled: true })
      await screen.findByRole('note')
      await user.type(await field(), 'Hello')
      await sendNow(user)
      await waitFor(() => expect(node.messages()).toHaveLength(1))
    })
  })

  it('cannot write from a browser whose device the org does not have, and says so', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ conversations: true })
    renderApp({ path: PATH, node, enrolled: false })
    expect(await screen.findByRole('heading', { level: 1, name: 'Lead' })).toBeInTheDocument()
    // Check the live notice in the same turn as the lookup, even when the chat redraws while the device is being read.
    const signingNotice = () => screen.getByText(/Add it there to write to an agent/)
    await waitFor(() => expect(signingNotice()).toBeInTheDocument())
    // A key the org does not hold has no custody to warn of: the way to add it is said instead.
    expect(screen.queryByText(/keeps its key/)).not.toBeInTheDocument()
    await user.type(await field(), 'hello')
    expect(send()).toBeDisabled()
    await user.keyboard('{Control>}{Enter}{/Control}')
    await act(async () => new Promise((resolve) => setTimeout(resolve, 300)))
    expect(signingNotice()).toBeInTheDocument()
    expect(node.messages()).toHaveLength(0)
  })
})
