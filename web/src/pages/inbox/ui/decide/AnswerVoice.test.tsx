import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { openComments, openDecide } from '@/test/inboxMenus'
import { FakeRecognition, installRecognition } from '@/test/fakeRecognition'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

// The inbox's words speak as talk's composer does (agency#4662): the same microphone and words, where the browser recognizes speech, and what is heard goes
// into the field for the owner to read and send, never sent by itself.

const field = () => screen.findByRole('textbox', { name: /^Comment/ })
const mic = () => screen.findByRole('button', { name: 'Voice input' })
const last = (): FakeRecognition => {
  const one = FakeRecognition.all.at(-1)
  if (one === undefined) throw new Error('nothing was started')
  return one
}
const hear = (text: string, isFinal = true) => act(() => last().say({ text, isFinal }))

async function listen(user: ReturnType<typeof userEvent.setup>): Promise<FakeRecognition> {
  await user.click(await mic())
  await waitFor(() => expect(last().isStarted).toBe(true))
  return last()
}

describe('speaking into the words of a request', () => {
  let uninstall = (): void => undefined
  beforeEach(() => {
    window.sessionStorage.clear()
    window.localStorage.clear()
  })
  afterEach(() => uninstall())

  it('draws no microphone in a browser that has no speech recognition', async () => {
    renderApp({ node: createTestNode(), path: PROPOSAL_OPEN, enrolled: true })
    await openComments()
    await field()
    expect(screen.queryByRole('button', { name: 'Voice input' })).not.toBeInTheDocument()
  })

  it('puts what is heard into the words where the cursor is, previews the guess in the field, and sends nothing by itself', async () => {
    uninstall = installRecognition({ onDevice: 'available' })
    const user = userEvent.setup()
    const node = createTestNode()
    renderApp({ node, path: PROPOSAL_OPEN, enrolled: true })
    await openComments()
    await user.type(await field(), 'Ship it Friday')
    await user.keyboard(`{Home}${'{ArrowRight}'.repeat(7)}`)
    await listen(user)
    hear('on', false)
    expect(await field()).toHaveValue('Ship it on Friday')
    hear('on')
    expect(await field()).toHaveValue('Ship it on Friday')
    await act(async () => new Promise((resolve) => setTimeout(resolve, 100)))
    expect(node.envelopes()).toHaveLength(0)
  })

  // The confirmation says back what is about to be signed: a voice still listening would change the words under it.
  it('stops listening when Decide is pressed, so that the confirmation says back the words the field held and they are the ones signed', async () => {
    uninstall = installRecognition({ onDevice: 'available' })
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.type(await field(), 'Fine.')
    const listening = await listen(user)
    hear('Ship it.', false)
    expect(await field()).toHaveValue('Fine. Ship it.')
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    const sheet = await screen.findByRole('alertdialog', { name: 'Decide on “Approve”?' })
    expect(listening.isAborted).toBe(true)
    hear(' And more.')
    expect(sheet.querySelector('.confirm-note')).toHaveTextContent(/^Fine\. Ship it\.$/)
    expect(sheet).not.toHaveTextContent('And more.')
    await user.click(within(sheet).getByRole('button', { name: 'Decide' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'approve', text: 'Fine. Ship it.' })
  })

  it('stops listening when the keys send', async () => {
    uninstall = installRecognition({ onDevice: 'available' })
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    const listening = await listen(user)
    hear('Ship it.', false)
    await user.keyboard('{Control>}{Enter}{/Control}')
    const sheet = await screen.findByRole('alertdialog', { name: 'Decide on “Approve”?' })
    expect(sheet).toHaveTextContent('Ship it.')
    expect(listening.isAborted).toBe(true)
  })

  it('sends the displayed comment while recognition is still listening', async () => {
    uninstall = installRecognition({ onDevice: 'available' })
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    const comments = await openComments()
    const listening = await listen(user)
    hear('Please wait.', false)
    expect(await field()).toHaveValue('Please wait.')
    await user.click(comments.getByRole('button', { name: 'Send a comment' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ text: 'Please wait.' })
    expect(listening.isAborted).toBe(true)
  })

  it.each([false, true])('uses the focused field at the start of a pointer press (comment: %s)', async (asComment) => {
    uninstall = installRecognition({ onDevice: 'available' })
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: false })
    if (asComment) await openComments()
    else await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    const box = await field()
    await user.type(box, 'Please wait.')
    await listen(user)
    hear('until Monday', false)
    expect(box).toHaveValue('Please wait. until Monday')
    act(() => box.focus())
    expect(box).toHaveValue('Please wait.')
    await user.click(screen.getByRole('button', { name: asComment ? 'Send a comment' : 'Decide with “Approve”' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]?.text).toBe('Please wait.')
  })

  describe('where the browser sends the audio away', () => {
    const question = () => screen.findByRole('alertdialog', { name: 'Send your speech to Apple?' })

    it.each([
      ['the box to decide', async (user: ReturnType<typeof userEvent.setup>) => user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))],
      ['the comments', async () => void (await openComments())],
    ])('asks in %s before it listens, keeps the box open, and listens once that is agreed to', async (_where, openBox) => {
      uninstall = installRecognition({})
      const user = userEvent.setup()
      renderApp({ path: PROPOSAL_OPEN, confirmBefore: true })
      await openBox(user)
      await user.click(await mic())
      const asked = await question()
      expect(FakeRecognition.all).toHaveLength(0)
      await user.click(within(asked).getByRole('button', { name: 'Agree and turn on' }))
      await waitFor(() => expect(last().isStarted).toBe(true))
      expect(await field()).toBeInTheDocument()
    })

    it('keeps the keys and the presses of the question from the request under it', async () => {
      uninstall = installRecognition({})
      const user = userEvent.setup()
      const { node } = renderApp({ path: PROPOSAL_OPEN, confirmBefore: false })
      const approve = (await openDecide()).getByRole('checkbox', { name: /Approve/ })
      await user.click(approve)
      await user.click(await mic())
      const asked = await question()
      await waitFor(() => expect(within(asked).getByRole('button', { name: 'Cancel' })).toHaveFocus())
      const pressAll = (): void => {
        fireEvent.keyDown(document.activeElement ?? document.body, { key: '1' })
        fireEvent.keyDown(document.activeElement ?? document.body, { key: 'Enter', ctrlKey: true })
      }
      pressAll()
      // Also with the focus on nothing, as after a press beside the question.
      act(() => (document.activeElement as HTMLElement).blur())
      fireEvent.keyDown(document.body, { key: '1' })
      fireEvent.keyDown(document.body, { key: 'Enter', ctrlKey: true })
      fireEvent.pointerDown(document.querySelector('[data-slot="alert-dialog-overlay"]') as HTMLElement)
      await act(async () => new Promise((resolve) => setTimeout(resolve, 100)))
      expect(node.envelopes()).toHaveLength(0)
      expect(screen.getByRole('alertdialog', { name: /^Send your speech/ })).toBeInTheDocument()
      expect(approve).toBeChecked()
      // Escape leaves the question alone: the box stays, with what is in it.
      await user.keyboard('{Escape}')
      await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
      expect(document.querySelector('.inbox-decide-menu')).not.toBeNull()
      expect(approve).toBeChecked()
      expect(FakeRecognition.all).toHaveLength(0)
    })
  })
})
