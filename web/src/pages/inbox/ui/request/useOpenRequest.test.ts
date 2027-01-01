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

it('keeps the selected section open, whatever the page says, until the viewer closes its box', () => {
  const cost = { id: 'cost', heading: 'Cost' }
  const allocation = { id: 'allocation', heading: 'Allocation' }
  const change = vi.fn()
  const draft: Draft = { choice: null, text: 'Please check.', place: cost }
  const { result } = renderHook(() => useOpenRequest(change, draft))
  const control = vi.fn()
  result.current.pageLinks.binding.control.current = control
  act(() => result.current.pageLinks.binding.onPhase({ name: 'running', scripts: true }))
  act(() => result.current.pageLinks.binding.onNews({ kind: 'places', places: [cost, allocation] }))
  act(() => result.current.toggleCommentMode())
  act(() => result.current.pageLinks.binding.onNews({ kind: 'picked', id: cost.id }))
  expect(result.current.commentPlace).toBe(cost.id)
  expect(result.current.pageLinks.isPicking).toBe(false)
  expect(control).toHaveBeenCalledExactlyOnceWith({ kind: 'pick' })
  act(() => result.current.pageLinks.binding.onNews({ kind: 'picked', id: allocation.id }))
  expect(change).toHaveBeenCalledExactlyOnceWith({ place: cost })
  expect(result.current.commentPlace).toBe(cost.id)
  act(() => result.current.closeCommentAt())
  expect(result.current.isCommentMode).toBe(true)
  expect(result.current.pageLinks.isPicking).toBe(true)
})
