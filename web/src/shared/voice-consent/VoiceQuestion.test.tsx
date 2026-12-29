import { render, screen, waitFor } from '@testing-library/react'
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
})
