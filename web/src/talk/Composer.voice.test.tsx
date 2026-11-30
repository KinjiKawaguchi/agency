import { act, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import sample from '../../../testdata/conversation.client.sample.json' with { type: 'json' }
import { MAX_MESSAGE_CHARACTERS } from '../device/messageText'
import { FakeRecognition, installRecognition } from '../test/fakeRecognition'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

const PATH = '/talk/acme/app/lead'
const field = () => screen.findByRole('textbox', { name: 'Message to Lead' })
const speakButton = () => screen.findByRole('button', { name: 'Speak' })
const voiceNote = () => document.querySelector('.talk-voice-note')
const last = (): FakeRecognition => {
  const one = FakeRecognition.all.at(-1)
  if (one === undefined) throw new Error('nothing was started')
  return one
}
const hear = (...heard: Array<{ text: string; isFinal: boolean }>) => act(() => last().say(...heard))
const final = (text: string) => ({ text, isFinal: true })
const guess = (text: string) => ({ text, isFinal: false })

/** Presses the microphone and waits for the browser's recognition to be started. */
async function listen(user: ReturnType<typeof userEvent.setup>): Promise<FakeRecognition> {
  const before = FakeRecognition.all.length
  await user.click(await speakButton())
  await waitFor(() => expect(FakeRecognition.all).toHaveLength(before + 1))
  await waitFor(() => expect(last().isStarted).toBe(true))
  return last()
}

describe('speaking a message into the composer', () => {
  let uninstall = (): void => undefined
  beforeEach(() => {
    window.sessionStorage.clear()
    window.localStorage.clear()
  })
  afterEach(() => uninstall())

  describe('where there is no voice', () => {
    it('draws no microphone and says nothing of voice in a browser that has no recognition', async () => {
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await field()
      expect(screen.queryByRole('button', { name: 'Speak' })).not.toBeInTheDocument()
      expect(screen.queryByRole('combobox', { name: 'Language you speak in' })).not.toBeInTheDocument()
      expect(screen.queryByText(/voice/i)).not.toBeInTheDocument()
    })

    it('draws none when the page is not a secure context, whatever the browser has', async () => {
      uninstall = installRecognition({ isSecure: false })
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await field()
      expect(screen.queryByRole('button', { name: 'Speak' })).not.toBeInTheDocument()
    })

    it('draws the microphone for the prefixed recognition too', async () => {
      uninstall = installRecognition({ prefixed: true, onDevice: 'available' })
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await field()
      expect(await speakButton()).toBeInTheDocument()
    })
  })

  describe('what is heard', () => {
    beforeEach(() => {
      uninstall = installRecognition({ onDevice: 'available' })
    })

    it('goes into the field as plain text where the cursor is, a space apart in English and none in Japanese, and starts nothing by itself', async () => {
      const user = userEvent.setup()
      const node = createTestNode({ conversations: true })
      renderApp({ path: PATH, node, enrolled: true })
      await user.type(await field(), 'Please')
      const recognition = await listen(user)
      expect(recognition).toMatchObject({ lang: 'en-US', continuous: true, interimResults: true })
      hear(final(' check the build'))
      expect(await field()).toHaveValue('Please check the build')
      hear(final('and tell me'))
      expect(await field()).toHaveValue('Please check the build and tell me')
      // Nothing was sent, signed or kept: only the field changed.
      await act(async () => new Promise((resolve) => setTimeout(resolve, 100)))
      expect(node.messages()).toHaveLength(0)
    })

    it('goes in at the cursor, not at the end', async () => {
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      const box = await field()
      await user.type(box, 'Please the build')
      // The cursor is moved with the keys, as the owner moves it.
      await user.keyboard(`{Home}${'{ArrowRight}'.repeat(6)}`)
      await user.click(await speakButton())
      await waitFor(() => expect(FakeRecognition.all).toHaveLength(1))
      hear(final('check'))
      expect(box).toHaveValue('Please check the build')
    })

    it('writes Japanese without a space, in the language of the page', async () => {
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true, locale: 'ja' })
      const box = await screen.findByRole('textbox', { name: 'Leadへのメッセージ' })
      await user.type(box, 'お願い')
      await user.click(screen.getByRole('button', { name: '話す' }))
      await waitFor(() => expect(FakeRecognition.all).toHaveLength(1))
      expect(last().lang).toBe('ja-JP')
      hear(final('ビルドを確認して'))
      expect(box).toHaveValue('お願いビルドを確認して')
    })

    it('shows what it still guesses at apart from the field, and never keeps it in the draft', async () => {
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await listen(user)
      hear(guess('check the bui'))
      expect(document.querySelector('.talk-interim')).toHaveTextContent('check the bui')
      expect(await field()).toHaveValue('')
      expect(window.sessionStorage.getItem('agency.drafts') ?? '').not.toContain('bui')
      hear(final('check the build'))
      expect(document.querySelector('.talk-interim')).toBeNull()
      expect(await field()).toHaveValue('check the build')
    })

    it('adds only the words that are new when the browser sends every result of the session again, and shows a result still guessed at apart', async () => {
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await listen(user)
      hear(final('Please check'))
      hear(final('the build'))
      expect(await field()).toHaveValue('Please check the build')
      // The second result is not final yet: it is the guess, apart from the field, and the first is not put in again.
      hear(guess('and tell'))
      expect(await field()).toHaveValue('Please check the build')
      expect(document.querySelector('.talk-interim')).toHaveTextContent('and tell')
      hear(final('and tell me'))
      expect(await field()).toHaveValue('Please check the build and tell me')
      expect(document.querySelector('.talk-interim')).toBeNull()
    })

    it('never sends: not what it heard, not what it guesses at, not a spoken "send", and not when it ends or time passes', async () => {
      const user = userEvent.setup()
      const node = createTestNode({ conversations: true })
      renderApp({ path: PATH, node, enrolled: true })
      await listen(user)
      hear(final('send it now'), guess('and send'))
      act(() => last().stop())
      await act(async () => new Promise((resolve) => setTimeout(resolve, 300)))
      expect(node.messages()).toHaveLength(0)
      expect(await field()).toHaveValue('send it now')
      expect(screen.getByRole('button', { name: 'Send' })).toBeEnabled()
    })

    it('stops what it listens to and drops what it still guesses at when the owner sends, and sends only what is in the field', async () => {
      const user = userEvent.setup()
      const node = createTestNode({ conversations: true })
      renderApp({ path: PATH, node, enrolled: true })
      const recognition = await listen(user)
      hear(final('Where are we'), guess(' on the pull'))
      await user.click(screen.getByRole('button', { name: 'Send' }))
      await waitFor(() => expect(node.messages()).toHaveLength(1))
      expect(node.messages()[0]?.body.text).toBe('Where are we')
      expect(recognition.isAborted).toBe(true)
      // What it hears after that is nobody’s: the field stays as the send left it.
      hear(final(' late words'))
      expect(await field()).toHaveValue('')
      expect(node.messages()).toHaveLength(1)
    })

    it('checks what was heard as what was typed: a control character or too many characters is not sent', async () => {
      const user = userEvent.setup()
      const node = createTestNode({ conversations: true })
      renderApp({ path: PATH, node, enrolled: true })
      await listen(user)
      hear(final(`hide${String.fromCodePoint(0x202e)}this`))
      expect(await screen.findByText(/holds a character that cannot be sent/)).toBeInTheDocument()
      expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled()
      hear(final('x'.repeat(MAX_MESSAGE_CHARACTERS + 1)))
      expect(await screen.findByText(/A message is at most/)).toBeInTheDocument()
      expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled()
      expect(node.messages()).toHaveLength(0)
    })

    it('stops when the page is hidden, and drops what it has when the page is left', async () => {
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      const recognition = await listen(user)
      const state = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden')
      act(() => void document.dispatchEvent(new Event('visibilitychange')))
      expect(recognition.isStarted).toBe(false)
      state.mockRestore()
      const again = await listen(user)
      act(() => void window.dispatchEvent(new Event('pagehide')))
      expect(again.isAborted).toBe(true)
    })

    it('stops listening when the page shows another agent’s conversation, and what is heard after that goes into nobody’s draft', async () => {
      const user = userEvent.setup()
      const other = { ...sample, talkWith: 'swe-1', label: 'SWE 1', entries: [] }
      const node = createTestNode({ conversations: true, conversationAnswers: { conversations: [sample, other] } })
      const { history } = renderApp({ path: PATH, node, enrolled: true })
      await user.type(await field(), 'for Lead')
      const recognition = await listen(user)
      hear(final(' now'))
      expect(await field()).toHaveValue('for Lead now')
      act(() => void history.push('/talk/acme/app/swe-1'))
      await waitFor(() => expect(recognition.isAborted).toBe(true))
      // What the stopped recognition still delivers is dropped, and the other agent's field is its own, empty.
      hear(final(' too late'))
      expect(await screen.findByRole('textbox', { name: 'Message to SWE 1' })).toHaveValue('')
      expect(screen.getByRole('button', { name: 'Speak' })).toHaveAttribute('aria-pressed', 'false')
      act(() => void history.push(PATH))
      expect(await field()).toHaveValue('for Lead now')
    })

    it('starts at the end of the draft of the agent now shown, not where the cursor was in the other', async () => {
      const user = userEvent.setup()
      const other = { ...sample, talkWith: 'swe-1', label: 'SWE 1', entries: [] }
      const node = createTestNode({ conversations: true, conversationAnswers: { conversations: [sample, other] } })
      window.sessionStorage.setItem('agency.drafts', JSON.stringify([['talk:acme:app:swe-1', { text: 'hello world', choice: null }]]))
      const { history } = renderApp({ path: PATH, node, enrolled: true })
      await user.type(await field(), 'ab')
      await listen(user)
      act(() => void history.push('/talk/acme/app/swe-1'))
      expect(await screen.findByRole('textbox', { name: 'Message to SWE 1' })).toHaveValue('hello world')
      await listen(user)
      hear(final('again'))
      expect(await screen.findByRole('textbox', { name: 'Message to SWE 1' })).toHaveValue('hello world again')
    })

    it('stops with the same button, and listens again after', async () => {
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      const first = await listen(user)
      expect(screen.getByRole('button', { name: 'Stop' })).toHaveAttribute('aria-pressed', 'true')
      await user.click(screen.getByRole('button', { name: 'Stop' }))
      expect(first.isStarted).toBe(false)
      expect(await screen.findByRole('button', { name: 'Speak' })).toHaveAttribute('aria-pressed', 'false')
      // Words that reach a recognition after it has ended belong to nobody: the field stays as it was.
      act(() => first.say({ text: 'late words', isFinal: true }))
      expect(await field()).toHaveValue('')
      const second = await listen(user)
      expect(second).not.toBe(first)
    })
  })

  describe('when it does not work', () => {
    beforeEach(() => {
      uninstall = installRecognition({ onDevice: 'available' })
    })

    it.each([
      ['not-allowed', 'The microphone is blocked for this site.'],
      ['service-not-allowed', 'The microphone is blocked for this site.'],
      ['network', 'did not answer'],
      ['audio-capture', 'No microphone was found.'],
      ['language-not-supported', 'cannot recognize this language'],
      ['something-new', 'Voice input stopped.'],
    ])('says why on %s, and typing goes on as it was', async (code, words) => {
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await user.type(await field(), 'typed')
      await listen(user)
      act(() => last().fail(code))
      expect(await screen.findByRole('alert')).toHaveTextContent(words)
      await user.type(await field(), ' more')
      expect(await field()).toHaveValue('typed more')
      expect(screen.getByRole('button', { name: 'Send' })).toBeEnabled()
    })

    it('says nothing when nothing was heard', async () => {
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await listen(user)
      act(() => last().fail('no-speech'))
      expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    })
  })

  describe('where the audio goes', () => {
    it('asks the browser to recognize on the device when it can, and then asks the owner nothing', async () => {
      uninstall = installRecognition({ onDevice: 'available' })
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      const recognition = await listen(user)
      expect(recognition.processLocally).toBe(true)
      expect(voiceNote()).toBeNull()
    })

    it('asks the owner when the browser says it cannot recognize on the device, as it does when it cannot say', async () => {
      uninstall = installRecognition({ onDevice: 'unavailable' })
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await field()
      await user.click(await speakButton())
      await waitFor(() => expect(voiceNote()).not.toBeNull())
      expect(FakeRecognition.all).toHaveLength(0)
      await user.click(screen.getByRole('button', { name: 'Speak anyway' }))
      expect(last().processLocally).toBeUndefined()
    })

    it('says that this browser sends the audio away and asks first, once for each language, and does not ask for the device’s own', async () => {
      uninstall = installRecognition({})
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await field()
      await user.click(await speakButton())
      await waitFor(() => expect(voiceNote()).not.toBeNull())
      expect(voiceNote()).toHaveTextContent('sends what you say to its maker’s service')
      expect(FakeRecognition.all).toHaveLength(0)
      await user.click(screen.getByRole('button', { name: 'Speak anyway' }))
      const first = last()
      expect(first.isStarted).toBe(true)
      expect(first.processLocally).toBeUndefined()
      expect(voiceNote()).toBeNull()
      await user.click(screen.getByRole('button', { name: 'Stop' }))
      // The same language again: agreed to already.
      await listen(user)
      expect(voiceNote()).toBeNull()
      await user.click(screen.getByRole('button', { name: 'Stop' }))
      // Another language is another recognition and may go elsewhere: asked again.
      await user.selectOptions(screen.getByRole('combobox', { name: 'Language you speak in' }), 'ja-JP')
      await user.click(await speakButton())
      await waitFor(() => expect(voiceNote()).not.toBeNull())
      expect(FakeRecognition.all).toHaveLength(2)
    })

    it('does not listen when the owner says not now, and remembers what they agreed to in this browser', async () => {
      uninstall = installRecognition({})
      const user = userEvent.setup()
      const { unmount } = renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await field()
      await user.click(await speakButton())
      await user.click(await screen.findByRole('button', { name: 'Not now' }))
      expect(voiceNote()).toBeNull()
      expect(FakeRecognition.all).toHaveLength(0)
      await user.click(await speakButton())
      await user.click(await screen.findByRole('button', { name: 'Speak anyway' }))
      unmount()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await field()
      await user.click(await speakButton())
      await waitFor(() => expect(FakeRecognition.all).toHaveLength(2))
      expect(voiceNote()).toBeNull()
    })

    it('stops what listens when the language is changed', async () => {
      uninstall = installRecognition({ onDevice: 'available' })
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      const recognition = await listen(user)
      await user.selectOptions(screen.getByRole('combobox', { name: 'Language you speak in' }), 'ja-JP')
      expect(recognition.isAborted).toBe(true)
      expect(await screen.findByRole('button', { name: 'Speak' })).toBeInTheDocument()
    })
  })

  describe('the owner’s choices', () => {
    beforeEach(() => {
      uninstall = installRecognition({ onDevice: 'available' })
    })

    it('draws no microphone when voice is turned off, keeps it so, and turns it on again', async () => {
      const user = userEvent.setup()
      const { unmount } = renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await field()
      await user.click(screen.getByRole('button', { name: 'Turn voice off' }))
      expect(screen.queryByRole('button', { name: 'Speak' })).not.toBeInTheDocument()
      expect(screen.queryByRole('combobox', { name: 'Language you speak in' })).not.toBeInTheDocument()
      unmount()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await field()
      expect(screen.queryByRole('button', { name: 'Speak' })).not.toBeInTheDocument()
      await user.click(screen.getByRole('button', { name: 'Turn voice on' }))
      expect(await speakButton()).toBeInTheDocument()
    })

    it('stops what listens when voice is turned off', async () => {
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      const recognition = await listen(user)
      await user.click(screen.getByRole('button', { name: 'Turn voice off' }))
      expect(recognition.isAborted).toBe(true)
    })

    it('keeps the language the owner picked, over the page’s', async () => {
      const user = userEvent.setup()
      const { unmount } = renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await field()
      await user.selectOptions(screen.getByRole('combobox', { name: 'Language you speak in' }), 'ja-JP')
      unmount()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await field()
      expect(screen.getByRole('combobox', { name: 'Language you speak in' })).toHaveValue('ja-JP')
      expect((await listen(user)).lang).toBe('ja-JP')
    })
  })
})
