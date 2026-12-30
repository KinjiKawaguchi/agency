// @vitest-environment jsdom
import { act, renderHook } from '@testing-library/react'
import type { Draft } from '@/entities/draft'
import { useOpenRequest } from './useOpenRequest'

it('clears the quoted composer state when keeping the comment clears its draft place', () => {
  const change = vi.fn()
  const draft: Draft = { choice: null, text: '“Current cost”\nPlease check.', place: { id: 'cost', heading: 'Cost' } }
  const { result, rerender } = renderHook((value) => useOpenRequest(change, value), { initialProps: draft })
  act(() => result.current.startQuoteAt('cost', '“Current cost”\n'))
  expect(result.current.commentPlace).toBe('cost')
  expect(result.current.isCommentMode).toBe(false)

  rerender({ choice: null, text: '' })
  expect(result.current.commentPlace).toBeUndefined()
  expect(result.current.quotePrefix).toBeUndefined()

  rerender(draft)
  expect(result.current.commentPlace).toBeUndefined()
  expect(change).not.toHaveBeenCalled()
})
