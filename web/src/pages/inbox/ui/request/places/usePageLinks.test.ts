// @vitest-environment jsdom
import { act, renderHook } from '@testing-library/react'
import { usePageLinks } from './usePageLinks'

// What the header keeps of the boxes the relay says: only those of places the relay listed, and none once the page no longer runs its scripts.

const PLACES = [{ id: 'cost', heading: 'Cost per month' }, { id: 'option-keep', heading: 'Keep' }]
const box = (id: string, top = 0) => ({ id, left: 1, top, width: 10, height: 10 })

function running() {
  const hook = renderHook(() => usePageLinks(() => undefined))
  act(() => {
    hook.result.current.binding.onPhase({ name: 'running', scripts: true })
    hook.result.current.binding.onNews({ kind: 'places', places: PLACES })
  })
  return hook
}

describe('the boxes of the page’s places', () => {
  it('keep only the boxes of places the relay listed', () => {
    const { result } = running()
    act(() => result.current.binding.onNews({ kind: 'boxes', boxes: [box('cost'), box('elsewhere'), box('option-keep', 5)] }))
    expect(result.current.boxes).toEqual([box('cost'), box('option-keep', 5)])
  })

  it('are cleared when the page stops', () => {
    const { result } = running()
    act(() => result.current.binding.onNews({ kind: 'boxes', boxes: [box('cost')] }))
    expect(result.current.boxes).toEqual([box('cost')])
    act(() => result.current.binding.onPhase({ name: 'ended', reason: 'hung' }))
    expect(result.current.boxes).toBeUndefined()
  })
})

it('shows a recommendation only for the page that said it', () => {
  const { result } = running()
  act(() => result.current.binding.onNews({ kind: 'recommends', option: 'keep' }))
  expect(result.current.recommended).toBe('keep')
  act(() => result.current.binding.onPhase({ name: 'waiting' }))
  act(() => result.current.binding.onPhase({ name: 'running', scripts: true }))
  expect(result.current.recommended).toBeUndefined()
})

it('ends a pick locally before its delayed page result arrives', () => {
  const picked = vi.fn()
  const { result } = renderHook(() => usePageLinks(picked))
  result.current.binding.control.current = vi.fn()
  act(() => result.current.binding.onPhase({ name: 'running', scripts: true }))
  act(() => result.current.binding.onNews({ kind: 'places', places: PLACES }))
  act(() => result.current.pick())
  act(() => result.current.stopPicking())
  act(() => result.current.binding.onNews({ kind: 'picked', id: 'cost' }))
  expect(picked).not.toHaveBeenCalled()
  expect(result.current.isPicking).toBe(false)
})
