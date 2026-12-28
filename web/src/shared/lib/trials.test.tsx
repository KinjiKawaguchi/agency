import { act, renderHook } from '@testing-library/react'
import { setLatencyShown, setTrying, useIsLatencyShown, useIsTrying, useTrial } from './trials'

const trial = () => renderHook(() => ({ ...useTrial('choice'), isTrying: useIsTrying() })).result

describe('trials', () => {
  beforeEach(() => window.localStorage.clear())

  it('shows the first look, whatever is kept, to a browser that tries nothing', () => {
    window.localStorage.setItem('agency.trial.choice', 'ink')
    expect(trial().current).toMatchObject({ look: 'thumb', isTrying: false })
  })

  it('keeps the look that is chosen, in every place that shows it', () => {
    setTrying(true)
    const here = trial()
    const there = trial()
    act(() => here.current.setLook('ink'))
    expect([here.current.look, there.current.look, trial().current.look]).toEqual(['ink', 'ink', 'ink'])
  })

  it('forgets the look that was chosen when it is turned off', () => {
    setTrying(true)
    const result = trial()
    act(() => result.current.setLook('line'))
    expect(result.current).toMatchObject({ look: 'line', isTrying: true })
    act(() => setTrying(false))
    expect(result.current).toMatchObject({ look: 'thumb', isTrying: false })
    act(() => setTrying(true))
    expect(result.current).toMatchObject({ look: 'thumb', isTrying: true })
  })

  it('shows the first look where the browser refuses to keep anything', () => {
    const refuse = () => { throw new DOMException('refused', 'SecurityError') }
    const spies = (['getItem', 'setItem', 'removeItem'] as const).map((name) => vi.spyOn(Storage.prototype, name).mockImplementation(refuse))
    setTrying(true)
    const result = trial()
    act(() => result.current.setLook('ink'))
    expect(result.current).toMatchObject({ look: 'thumb', isTrying: false })
    setTrying(false)
    for (const spy of spies) spy.mockRestore()
  })

  it('shows the way to the latency only while the developer features are on, and forgets it when they go off', () => {
    const { result } = renderHook(useIsLatencyShown)
    act(() => setLatencyShown(true))
    expect(result.current).toBe(false)
    act(() => setTrying(true))
    expect(result.current).toBe(true)
    act(() => setTrying(false))
    act(() => setTrying(true))
    expect(result.current).toBe(false)
  })

  it('shows the first look for one that is no longer tried', () => {
    setTrying(true)
    window.localStorage.setItem('agency.trial.choice', 'gone')
    expect(trial().current.look).toBe('thumb')
  })
})
