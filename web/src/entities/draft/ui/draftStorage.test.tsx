import { act, renderHook } from '@testing-library/react'
import { withDraft } from '../model/drafts'
import { useStoredDrafts } from './draftStorage'

beforeEach(() => window.sessionStorage.clear())

it('has no drafts and keeps none while the account is not read, and then those of the account', () => {
  window.sessionStorage.setItem('agency.drafts.alice', JSON.stringify([['request', { text: 'my comment', choice: null }]]))
  const { result, rerender } = renderHook(({ account }: { account: string | undefined }) => useStoredDrafts(account), { initialProps: { account: undefined as string | undefined } })
  expect(result.current[0].size).toBe(0)
  act(() => result.current[1]((now) => withDraft(now, 'request', { text: 'of nobody' })))
  expect(result.current[0].size).toBe(0)
  rerender({ account: 'alice' })
  expect(result.current[0].get('request')?.text).toBe('my comment')
  // What was handed out for an account changes that account's drafts, also once another one is on the page.
  const ofAlice = result.current[1]
  rerender({ account: 'bob' })
  act(() => ofAlice((now) => withDraft(now, 'request', { text: 'longer' })))
  expect(result.current[0].size).toBe(0)
  rerender({ account: 'alice' })
  expect(result.current[0].get('request')?.text).toBe('longer')
})
