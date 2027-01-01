// @vitest-environment jsdom
import { act, renderHook } from '@testing-library/react'
import { useExplanationWatch, useWatches } from './useExplanationWatch'

const useWatch = (id: string, key: string) => useExplanationWatch(useWatches(), id, key)

describe('the watch of the open request', () => {
  it('holds when the explanation shown changes, and stops holding once it is read, with the next confirmation forced until it is asked', () => {
    const { result, rerender } = renderHook(({ key }) => useWatch('r-1|true', key), { initialProps: { key: 'first' } })
    expect(result.current.isHeld).toBe(false)
    rerender({ key: 'second' })
    expect(result.current.isHeld).toBe(true)
    act(() => result.current.read())
    expect(result.current.isHeld).toBe(false)
    expect(result.current.isConfirmationForced).toBe(true)
    act(() => result.current.confirmationAsked())
    expect(result.current.isConfirmationForced).toBe(false)
  })

  it('starts again from what is shown when another request is open, or the same one is drawn differently', () => {
    const { result, rerender } = renderHook(({ id, key }) => useWatch(id, key), { initialProps: { id: 'r-1|true', key: 'first' } })
    rerender({ id: 'r-1|true', key: 'second' })
    expect(result.current.isHeld).toBe(true)
    rerender({ id: 'r-2|true', key: 'second' })
    expect(result.current.isHeld).toBe(false)
    // The capability arrives after the request was opened: what is drawn changes, and nothing is held for it.
    rerender({ id: 'r-2|false', key: 'null' })
    expect(result.current.isHeld).toBe(false)
  })

  it('does not force the confirmation for what was read when nothing had changed', () => {
    const { result } = renderHook(() => useWatch('r-1|true', 'first'))
    act(() => result.current.read())
    expect(result.current.isConfirmationForced).toBe(false)
  })

  it('remembers each request’s explanation after opening another request', () => {
    const { result, rerender } = renderHook(({ id, key }) => useWatch(id, key), { initialProps: { id: 'r-1|true', key: 'first' } })
    rerender({ id: 'r-2|true', key: 'another request' })
    rerender({ id: 'r-1|true', key: 'first revised' })
    expect(result.current.isHeld).toBe(true)
    act(() => result.current.read())
    rerender({ id: 'r-2|true', key: 'another request' })
    rerender({ id: 'r-1|true', key: 'first revised' })
    expect(result.current.isHeld).toBe(false)
    expect(result.current.isConfirmationForced).toBe(true)
  })

  it('is one for two places that show the same request', () => {
    const { result, rerender } = renderHook(({ key }) => {
      const watches = useWatches()
      return [useExplanationWatch(watches, 'r-1|true', key), useExplanationWatch(watches, 'r-1|true', key)] as const
    }, { initialProps: { key: 'first' } })
    rerender({ key: 'second' })
    expect(result.current.map((one) => one.isHeld)).toEqual([true, true])
    act(() => result.current[0].read())
    expect(result.current.map((one) => one.isHeld)).toEqual([false, false])
    expect(result.current[1].isConfirmationForced).toBe(true)
  })
})
