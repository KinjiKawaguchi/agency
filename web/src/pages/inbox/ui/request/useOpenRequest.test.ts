// @vitest-environment jsdom
import { act, renderHook } from '@testing-library/react'
import { useOpenRequest } from './useOpenRequest'

it('clears the quoted composer state when keeping the comment clears its draft place', () => {
  const change = vi.fn()
  const draft = { place: 'cost' as string | undefined }
  const { result, rerender } = renderHook(({ place }) => useOpenRequest(change, place), { initialProps: draft })
  act(() => result.current.startQuoteAt('cost', '“Current cost”\n'))
  expect(result.current.commentPlace).toBe('cost')
  expect(result.current.isCommentMode).toBe(false)

  rerender({ place: undefined })
  expect(result.current.commentPlace).toBeUndefined()
  expect(result.current.quotePrefix).toBeUndefined()

  rerender(draft)
  expect(result.current.commentPlace).toBeUndefined()
  expect(change).not.toHaveBeenCalled()
})
