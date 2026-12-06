// @vitest-environment jsdom
import { act, renderHook } from '@testing-library/react'
import { useFolding } from './foldState'

const key = (org: string): string => `agency.orgchart.folded.${org}`

beforeEach(() => window.localStorage.clear())

describe('the units a viewer folded, kept for each org', () => {
  it('starts with nothing folded, whatever the units, and folds and opens as the viewer acts', () => {
    const units = ['a1', 'a2', 'a3']
    const { result } = renderHook(() => useFolding('alpha', units))
    expect([...result.current.folded]).toEqual([])
    act(() => result.current.toggle('a2'))
    expect([...result.current.folded]).toEqual(['a2'])
    act(() => result.current.foldAll())
    expect([...result.current.folded].sort()).toEqual(['a1', 'a2', 'a3'])
    act(() => result.current.unfoldAll())
    expect([...result.current.folded]).toEqual([])
  })

  it('follows the org: another org starts from what was kept for that one, and what was folded in the first is not written for the second', () => {
    window.localStorage.setItem(key('beta'), JSON.stringify(['b1']))
    const { result, rerender } = renderHook(({ org, units }) => useFolding(org, units), { initialProps: { org: 'alpha', units: ['a1', 'a2'] } })
    act(() => result.current.toggle('a1'))
    expect(window.localStorage.getItem(key('alpha'))).toBe(JSON.stringify(['a1']))
    rerender({ org: 'beta', units: ['b1', 'b2'] })
    expect([...result.current.folded]).toEqual(['b1'])
    expect(window.localStorage.getItem(key('beta'))).toBe(JSON.stringify(['b1']))
    // Back to the first, which keeps what was folded in it.
    rerender({ org: 'alpha', units: ['a1', 'a2'] })
    expect([...result.current.folded]).toEqual(['a1'])
  })

  it('folds in the second org without touching the first', () => {
    const { result, rerender } = renderHook(({ org, units }) => useFolding(org, units), { initialProps: { org: 'alpha', units: ['a1'] } })
    act(() => result.current.toggle('a1'))
    rerender({ org: 'beta', units: ['b1'] })
    act(() => result.current.toggle('b1'))
    expect(window.localStorage.getItem(key('beta'))).toBe(JSON.stringify(['b1']))
    expect(window.localStorage.getItem(key('alpha'))).toBe(JSON.stringify(['a1']))
  })

  it('keeps only units the chart still has, and reads right from what is not a list or not JSON', () => {
    window.localStorage.setItem(key('alpha'), JSON.stringify(['a1', 'gone', 7]))
    expect([...renderHook(() => useFolding('alpha', ['a1', 'a2'])).result.current.folded]).toEqual(['a1'])
    window.localStorage.setItem(key('alpha'), '{"not":"a list"}')
    expect([...renderHook(() => useFolding('alpha', ['a1'])).result.current.folded]).toEqual([])
    window.localStorage.setItem(key('alpha'), '{broken')
    expect([...renderHook(() => useFolding('alpha', ['a1'])).result.current.folded]).toEqual([])
  })

  it('reads right when the browser refuses to keep anything', () => {
    const refuse = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('full')
    })
    const { result } = renderHook(() => useFolding('alpha', ['a1']))
    act(() => result.current.toggle('a1'))
    expect([...result.current.folded]).toEqual(['a1'])
    refuse.mockRestore()
  })
})
