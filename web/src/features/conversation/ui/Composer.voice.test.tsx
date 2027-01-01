import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import sample from '../../../../../testdata/conversation.client.sample.json' with { type: 'json' }
import { MAX_MESSAGE_CHARACTERS } from '@/shared/messageText'
import { stopListening } from '@/shared/voice'
import { FakeRecognition, installRecognition } from '@/test/fakeRecognition'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const PATH = '/talk/acme/app/lead'
const field = () => screen.findByRole('textbox', { name: 'Message to Lead' })
const speakButton = () => screen.findByRole('button', { name: 'Voice input' })
const micNow = () => screen.getByRole('button', { name: 'Voice input' })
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
      expect(screen.queryByRole('button', { name: 'Voice input' })).not.toBeInTheDocument()
      expect(screen.queryByText(/voice/i)).not.toBeInTheDocument()
    })

    it('draws none when the page is not a secure context, whatever the browser has', async () => {
      uninstall = installRecognition({ isSecure: false })
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await field()
      expect(screen.queryByRole('button', { name: 'Voice input' })).not.toBeInTheDocument()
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
      await user.click(screen.getByRole('button', { name: '声で入力' }))
      await waitFor(() => expect(FakeRecognition.all).toHaveLength(1))
      expect(last().lang).toBe('ja-JP')
      hear(final('ビルドを確認して'))
      expect(box).toHaveValue('お願いビルドを確認して')
    })

    it('shows what it still guesses at in the field, and never keeps it in the draft', async () => {
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await listen(user)
      hear(guess('check the bui'))
      expect(await field()).toHaveValue('check the bui')
      expect(document.querySelectorAll('.voice-bars i')).toHaveLength(5)
      expect(window.sessionStorage.getItem('agency.drafts.alice') ?? '').not.toContain('bui')
      hear(final('check the build'))
      expect(document.querySelector('.talk-interim')).toBeNull()
      expect(await field()).toHaveValue('check the build')
    })

    it('adds only the words that are new when the browser sends every result of the session again, and previews a result still guessed at', async () => {
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await listen(user)
      hear(final('Please check'))
      hear(final('the build'))
      expect(await field()).toHaveValue('Please check the build')
      // The second result previews in place without inserting the first one again.
      hear(guess('and tell'))
      expect(await field()).toHaveValue('Please check the build and tell')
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
      expect(screen.getByRole('button', { name: /^Send \(/ })).toBeEnabled()
    })

    it('sends the full displayed field and stops dictation when the owner presses Send', async () => {
      const user = userEvent.setup()
      const node = createTestNode({ conversations: true })
      renderApp({ path: PATH, node, enrolled: true })
      const recognition = await listen(user)
      hear(final('Where are we'), guess(' on the pull'))
      await user.click(screen.getByRole('button', { name: /^Send \(/ }))
      await waitFor(() => expect(node.messages()).toHaveLength(1))
      expect(node.messages()[0]?.body.text).toBe('Where are we on the pull')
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
      expect(screen.getByRole('button', { name: /^Send \(/ })).toBeDisabled()
      hear(final('x'.repeat(MAX_MESSAGE_CHARACTERS + 1)))
      expect(await screen.findByText(/A message is at most/)).toBeInTheDocument()
      expect(screen.getByRole('button', { name: /^Send \(/ })).toBeDisabled()
      expect(node.messages()).toHaveLength(0)
    })

    it('sends the words in focus when a pointer press begins on Send', async () => {
      const user = userEvent.setup()
      const node = createTestNode({ conversations: true })
      renderApp({ path: PATH, node, enrolled: true })
      const box = await field()
      await user.type(box, 'Please check.')
      await listen(user)
      hear(guess('the build'))
      expect(box).toHaveValue('Please check. the build')
      act(() => box.focus())
      expect(box).toHaveValue('Please check.')
      await user.click(screen.getByRole('button', { name: /^Send \(/ }))
      await waitFor(() => expect(node.messages()).toHaveLength(1))
      expect(node.messages()[0]?.body.text).toBe('Please check.')
    })

    it('retries the words in focus when a pointer press begins on Send again', async () => {
      const user = userEvent.setup()
      const node = createTestNode({ conversations: true })
      renderApp({ path: PATH, node, enrolled: true })
      const box = await field()
      await user.type(box, 'Please check.')
      const send = screen.getByRole('button', { name: /^Send \(/ })
      await waitFor(() => expect(send).toBeEnabled())
      const sign = vi.spyOn(crypto.subtle, 'sign').mockRejectedValueOnce(new Error('Could not sign'))
      try {
        await user.click(send)
        const retry = await within(document.querySelector('.talk-composer') as HTMLElement).findByRole('button', { name: 'Send again' })
        await listen(user)
        hear(guess('the build'))
        expect(box).toHaveValue('Please check. the build')
        act(() => box.focus())
        expect(box).toHaveValue('Please check.')
        await user.click(retry)
        await waitFor(() => expect(node.messages()).toHaveLength(1))
        expect(node.messages()[0]?.body.text).toBe('Please check.')
      } finally {
        sign.mockRestore()
      }
    })

    it('stops listening when the viewer removes hidden characters from the preview', async () => {
      const user = userEvent.setup()
      const node = createTestNode({ conversations: true })
      renderApp({ path: PATH, node, enrolled: true })
      const recognition = await listen(user)
      hear(guess('Check \u2066the build'))
      await user.click(screen.getByRole('button', { name: 'Remove them' }))
      expect(recognition.isAborted).toBe(true)
      hear(final('Check the build'))
      expect(await field()).toHaveValue('Check the build')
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
      expect(micNow()).toHaveAttribute('aria-pressed', 'false')
      act(() => void history.push(PATH))
      expect(await field()).toHaveValue('for Lead now')
    })

    it('starts at the end of the draft of the agent now shown, not where the cursor was in the other', async () => {
      const user = userEvent.setup()
      const other = { ...sample, talkWith: 'swe-1', label: 'SWE 1', entries: [] }
      const node = createTestNode({ conversations: true, conversationAnswers: { conversations: [sample, other] } })
      window.sessionStorage.setItem('agency.drafts.alice', JSON.stringify([['talk:acme:app:swe-1', { text: 'hello world', choice: null }]]))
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
      const stop = screen.getByRole('button', { name: 'Stop voice input' })
      expect(stop).toHaveAttribute('title', 'Stop voice input')
      expect(stop).toHaveAttribute('aria-pressed', 'true')
      await user.click(stop)
      expect(first.isStarted).toBe(false)
      expect(await speakButton()).toHaveAttribute('aria-pressed', 'false')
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
      expect(await screen.findByText(new RegExp(words))).toBeInTheDocument()
      await user.type(await field(), ' more')
      expect(await field()).toHaveValue('typed more')
      expect(screen.getByRole('button', { name: /^Send \(/ })).toBeEnabled()
    })

    it('sends nothing for the key that sends when it is pressed on the notice, which stands outside the box', async () => {
      const user = userEvent.setup()
      const node = createTestNode({ conversations: true })
      renderApp({ path: PATH, node, enrolled: true })
      await user.type(await field(), 'typed')
      await listen(user)
      act(() => last().fail('network'))
      const again = await screen.findByRole('button', { name: 'Speak again' })
      const send = screen.getByRole('button', { name: /^Send \(/ })
      await waitFor(() => expect(send).toBeEnabled())
      fireEvent.keyDown(again, { key: 'Enter', ctrlKey: true })
      // A send that was started shows at once: the button is off while the message is signed.
      expect(send).toBeEnabled()
      await act(async () => new Promise((resolve) => setTimeout(resolve, 100)))
      expect(node.messages()).toHaveLength(0)
      expect(await field()).toHaveValue('typed')
    })

    it('says nothing when nothing was heard', async () => {
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await listen(user)
      act(() => last().fail('no-speech'))
      expect(screen.queryByText(/You can keep typing/)).not.toBeInTheDocument()
    })
  })

  describe('where the audio goes, and what the owner chose in the settings', () => {
    const choose = (settings: object): void => window.localStorage.setItem('agency.voice', JSON.stringify(settings))

    it('asks the browser to recognize on the device when it can, and then sends the owner nowhere', async () => {
      uninstall = installRecognition({ onDevice: 'available' })
      const user = userEvent.setup()
      const { history } = renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      const recognition = await listen(user)
      expect(recognition.processLocally).toBe(true)
      expect(history.location.pathname).toBe(PATH)
    })

    const question = () => screen.findByRole('alertdialog', { name: 'Send your speech to Apple?' })
    const agree = async (user: ReturnType<typeof userEvent.setup>): Promise<void> => user.click(within(await question()).getByRole('button', { name: 'Agree and turn on' }))
    /** What another tab does: it writes, and this one hears of it. */
    const chooseElsewhere = (settings: object): void =>
      act(() => {
        choose(settings)
        window.dispatchEvent(new StorageEvent('storage'))
      })

    it.each([['unavailable' as const], [undefined]])('asks in place, and listens to nothing, when the browser sends the audio away and nothing was agreed to (on the device: %s)', async (onDevice) => {
      uninstall = installRecognition(onDevice === undefined ? {} : { onDevice })
      const user = userEvent.setup()
      const { history } = renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await user.click(await speakButton())
      await question()
      expect(FakeRecognition.all).toHaveLength(0)
      expect(history.location.pathname).toBe(PATH)
      await user.click(screen.getByRole('button', { name: 'Cancel' }))
      await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
      await act(async () => {})
      expect(FakeRecognition.all).toHaveLength(0)
      expect(window.localStorage.getItem('agency.voice')).toBeNull()
      expect(micNow()).toHaveAttribute('aria-pressed', 'false')
    })

    it('listens once the owner agreed, and does not ask again, in another language either', async () => {
      uninstall = installRecognition({})
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await user.click(await speakButton())
      await agree(user)
      await waitFor(() => expect(FakeRecognition.all).toHaveLength(1))
      expect(last().isStarted).toBe(true)
      expect(last().processLocally).toBeUndefined()
      await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
      await user.click(screen.getByRole('button', { name: 'Stop voice input' }))
      chooseElsewhere({ isOff: false, language: 'ja-JP', maySend: true })
      expect((await listen(user)).lang).toBe('ja-JP')
      expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    })

    it('asks again where an agreement was kept by language', async () => {
      uninstall = installRecognition({})
      choose({ isOff: false, language: 'en-US', agreedToSend: ['en-US'] })
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await user.click(await speakButton())
      await question()
      expect(FakeRecognition.all).toHaveLength(0)
      expect(window.localStorage.getItem('agency.voice')).not.toContain('agreedToSend')
    })

    it.each([['kept on the device', 'available' as const], ['sent away', undefined]])('stops what listens when voice is turned off, with the audio %s', async (_where, onDevice) => {
      uninstall = installRecognition(onDevice === undefined ? {} : { onDevice })
      choose({ isOff: false, maySend: true })
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      const recognition = await listen(user)
      chooseElsewhere({ isOff: true, maySend: false })
      expect(recognition.isAborted).toBe(true)
    })

    it('stops what listens when only the agreement is gone, and the audio is sent away', async () => {
      uninstall = installRecognition({})
      choose({ isOff: false, maySend: true })
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      const recognition = await listen(user)
      chooseElsewhere({ isOff: false, maySend: false })
      expect(recognition.isAborted).toBe(true)
    })

    describe('while the browser has not yet said where it recognizes', () => {
      /** The browser answers when the test says so. */
      const answers: Array<(is: string) => void> = []
      beforeEach(() => {
        answers.length = 0
        uninstall = installRecognition({})
        FakeRecognition.available = () => new Promise((resolve) => answers.push(resolve))
      })
      const answer = (is: string): Promise<void> => act(async () => answers.at(-1)?.(is))

      it('starts nothing after a press when voice is turned off meanwhile, nor when it is turned on again', async () => {
        choose({ isOff: false, maySend: true })
        const user = userEvent.setup()
        renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
        await user.click(await speakButton())
        expect(answers).toHaveLength(1)
        chooseElsewhere({ isOff: true, maySend: false })
        chooseElsewhere({ isOff: false, maySend: true })
        await answer('available')
        expect(FakeRecognition.all).toHaveLength(0)
        expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
      })

      // The choices are written with no word to this tab: what counts is how they stand as it would start.
      it.each([
        ['voice is off', { isOff: true, maySend: false }],
        ['the agreement is gone', { isOff: false, maySend: false }],
      ])('looks once more after the agreement, and does not start when %s by then', async (_what, by) => {
        const user = userEvent.setup()
        renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
        await user.click(await speakButton())
        await answer('unavailable')
        await agree(user)
        await waitFor(() => expect(answers).toHaveLength(2))
        choose(by)
        await answer('unavailable')
        expect(FakeRecognition.all).toHaveLength(0)
      })

      it.each([
        ['a message is sent', () => stopListening()],
        ['the page is left', (away: () => void) => away()],
      ])('does not start after the agreement when %s by then', async (_what, happen) => {
        const user = userEvent.setup()
        const { unmount } = renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
        await user.click(await speakButton())
        await answer('unavailable')
        await agree(user)
        await waitFor(() => expect(answers).toHaveLength(2))
        act(() => happen(unmount))
        await answer('unavailable')
        expect(FakeRecognition.all).toHaveLength(0)
      })
    })

    it('takes the question away, and agrees to nothing, when voice is turned off elsewhere or a message is sent', async () => {
      uninstall = installRecognition({})
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await user.click(await speakButton())
      await question()
      act(() => stopListening())
      await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
      await user.click(micNow())
      await question()
      chooseElsewhere({ isOff: true, maySend: false })
      await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
      expect(FakeRecognition.all).toHaveLength(0)
    })

    it('leaves voice off when it was turned off with no word to this tab and the question is agreed to', async () => {
      uninstall = installRecognition({})
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await user.click(await speakButton())
      await question()
      choose({ isOff: true, maySend: false })
      await agree(user)
      await act(async () => {})
      expect(FakeRecognition.all).toHaveLength(0)
      expect(JSON.parse(window.localStorage.getItem('agency.voice') ?? 'null')).toEqual({ isOff: true, maySend: false })
    })

    it('draws the microphone with voice off, and pressing it opens the voice row of the settings and listens to nothing', async () => {
      uninstall = installRecognition({ onDevice: 'available' })
      choose({ isOff: true, language: undefined, maySend: false })
      const user = userEvent.setup()
      const { history } = renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await field()
      // With voice off the microphone says why pressing it opens the settings, as its name and its hover.
      const mic = await screen.findByRole('button', { name: 'Voice input is off. This opens its settings.' })
      expect(mic).toHaveAttribute('title', 'Voice input is off. This opens its settings.')
      expect(screen.queryByRole('button', { name: 'Voice input' })).not.toBeInTheDocument()
      await user.click(mic)
      await waitFor(() => expect(history.location.pathname).toBe('/settings'))
      expect(history.location.search).toContain('item=look')
      expect(FakeRecognition.all).toHaveLength(0)
    })

    it('says in Japanese why the microphone opens the settings when voice is off', async () => {
      uninstall = installRecognition({ onDevice: 'available' })
      choose({ isOff: true, language: undefined, maySend: false })
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true, locale: 'ja' })
      expect(await screen.findByRole('button', { name: '声で入力はオフです。設定を開きます' })).toBeInTheDocument()
    })

    it('keeps the language the owner picked, over the page’s', async () => {
      uninstall = installRecognition({ onDevice: 'available' })
      choose({ isOff: false, language: 'ja-JP', maySend: false })
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      await field()
      expect((await listen(user)).lang).toBe('ja-JP')
    })

    it('stops what listens when the language is changed in the settings', async () => {
      uninstall = installRecognition({ onDevice: 'available' })
      const user = userEvent.setup()
      renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
      const recognition = await listen(user)
      act(() => {
        choose({ isOff: false, language: 'ja-JP', maySend: false })
        window.dispatchEvent(new StorageEvent('storage'))
      })
      await waitFor(() => expect(recognition.isAborted).toBe(true))
      expect(micNow()).toHaveAttribute('aria-pressed', 'false')
    })
  })
})
