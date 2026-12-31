import { render, screen, waitFor } from '@testing-library/react'
import { useState } from 'react'
import userEvent from '@testing-library/user-event'
import { I18nProvider } from '@/i18n'
import { ToastProvider } from '@/shared/Toasts'
import { AskVoice } from './AskVoice'
import { VoiceQuestion } from './VoiceQuestion'

const CHROMIUM = { vendor: 'Google Inc.', brands: ['Chromium', 'Google Chrome'] }

function as(self: { vendor: string; brands?: readonly string[] }): void {
  Object.defineProperty(navigator, 'vendor', { value: self.vendor, configurable: true })
  Object.defineProperty(navigator, 'userAgentData', { value: self.brands === undefined ? undefined : { mobile: false, brands: self.brands.map((brand) => ({ brand })) }, configurable: true })
}

/** A microphone that asks, a field beside it, and what else has the focus once the question is answered. */
function Asking({ onAnswer }: { onAnswer?: () => void }) {
  const [isOpen, setOpen] = useState(false)
  const close = (): void => { setOpen(false); onAnswer?.() }
  return (
    <I18nProvider initial="en">
      <ToastProvider>
        <button type="button" onClick={() => setOpen(true)}>Microphone</button>
        <input aria-label="Field" />
        <VoiceQuestion isOpen={isOpen} onClose={close} onAgree={close} />
      </ToastProvider>
    </I18nProvider>
  )
}

describe('the question before speech leaves the browser', () => {
  afterEach(() => {
    Reflect.deleteProperty(navigator, 'vendor')
    Reflect.deleteProperty(navigator, 'userAgentData')
  })

  // jsdom says it is Safari's: each browser is set, so that none is right by chance.
  it.each([
    ['Google', 'Chrome’s', CHROMIUM],
    ['Microsoft', 'Edge’s', { vendor: 'Google Inc.', brands: ['Chromium', 'Microsoft Edge'] }],
    ['Apple', 'Safari’s', { vendor: 'Apple Computer, Inc.' }],
    ['the browser’s maker', 'The browser’s', { vendor: '' }],
  ])('names %s, where the browser says that it is its own', (company, whose, self) => {
    as(self)
    render(
      <I18nProvider initial="en">
        <AskVoice isOpen onClose={() => undefined} onAgree={() => undefined} />
      </I18nProvider>,
    )
    const asked = screen.getByRole('alertdialog', { name: `Send your speech to ${company}?` })
    expect(asked).toHaveAccessibleDescription(`${whose} speech recognition is used. What you say goes to ${company}, and comes into the field as text.`)
  })

  it('starts on Cancel, and agrees only by its own button', async () => {
    as(CHROMIUM)
    const user = userEvent.setup()
    const said: string[] = []
    render(
      <I18nProvider initial="en">
        <ToastProvider>
          <VoiceQuestion isOpen onClose={() => said.push('closed')} onAgree={() => said.push('agreed')} />
        </ToastProvider>
      </I18nProvider>,
    )
    await waitFor(() => expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus())
    await user.keyboard('{Enter}')
    expect(said).toEqual(['closed'])
    await user.click(screen.getByRole('button', { name: 'Agree and turn on' }))
    expect(said).toEqual(['closed', 'agreed'])
  })

  it.each(['Cancel', 'Agree and turn on'])('gives the focus back to what asked, at once with the press on %s', async (answer) => {
    as(CHROMIUM)
    const user = userEvent.setup()
    render(<Asking />)
    await user.click(screen.getByRole('button', { name: 'Microphone' }))
    await waitFor(() => expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus())
    screen.getByRole('button', { name: answer }).click()
    // Not a wait: the dialog may still be fading out.
    await Promise.resolve()
    expect(screen.getByText('Microphone')).toHaveFocus()
  })

  it('leaves the focus where the page has put it meanwhile', async () => {
    as(CHROMIUM)
    const user = userEvent.setup()
    render(<Asking onAnswer={() => document.querySelector('input')?.focus()} />)
    await user.click(screen.getByRole('button', { name: 'Microphone' }))
    await waitFor(() => expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus())
    await user.click(screen.getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull())
    expect(document.querySelector('input')).toHaveFocus()
  })
})
