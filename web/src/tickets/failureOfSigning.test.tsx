import { renderHook } from '@testing-library/react'
import type { ReactNode } from 'react'
import { SignInExpiredError } from '../api/session'
import { CannotSignError } from '../device/useDecide'
import { I18nProvider, useI18n } from '../i18n'
import { failureOfSigning } from '../units/tabs/tasks/usePrioritySender'

const wordsOf = (locale: 'en' | 'ja', failure: unknown): string => {
  const wrapper = ({ children }: { children: ReactNode }) => <I18nProvider initial={locale}>{children}</I18nProvider>
  const { result } = renderHook(() => failureOfSigning(useI18n().t, failure), { wrapper })
  return result.current
}

describe('the words of a failure to send a priority', () => {
  it('say that it could not be sent, and never the message of what was thrown, which can be a browser’s or a system’s text', () => {
    const thrown = new Error('NotAllowedError: The operation either timed out or was not allowed.')
    expect(wordsOf('en', thrown)).toBe('The priority could not be sent.')
    expect(wordsOf('ja', thrown)).toBe('優先度を送れませんでした。')
    expect(wordsOf('en', 'a text that was thrown as it is')).toBe('The priority could not be sent.')
  })

  it('keep their own words for a sign-in that expired and a device that cannot sign', () => {
    expect(wordsOf('en', new SignInExpiredError())).toBe('Your sign-in expired. Reload to sign in again.')
    expect(wordsOf('en', new CannotSignError('unsupported'))).toMatch(/^This browser cannot make the key that signs decisions\. Open the page in a current/)
    expect(wordsOf('en', new CannotSignError('not-added'))).toBe('Add this device to decide or comment. What you wrote is kept.')
  })
})
