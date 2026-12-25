import { act, renderHook } from '@testing-library/react'
import { readTrialsOf, useIsTrying, useTrial } from './trials'

const trial = () => renderHook(() => ({ ...useTrial('choice'), isTrying: useIsTrying() })).result

describe('trials', () => {
  beforeEach(() => window.localStorage.clear())

  it('shows the first look, whatever is kept, to a browser that tries nothing', () => {
    window.localStorage.setItem('agency.trial.choice', 'ink')
    expect(trial().current).toMatchObject({ look: 'thumb', isTrying: false })
  })

  it('keeps the look that is chosen, in every place that shows it', () => {
    readTrialsOf('?trials=on')
    const here = trial()
    const there = trial()
    act(() => here.current.setLook('ink'))
    expect([here.current.look, there.current.look, trial().current.look]).toEqual(['ink', 'ink', 'ink'])
  })

  it('stays on in the next visit, and ends when it is turned off', () => {
    readTrialsOf('?trials=on')
    readTrialsOf('')
    const result = trial()
    act(() => result.current.setLook('line'))
    expect(result.current).toMatchObject({ look: 'line', isTrying: true })
    act(() => readTrialsOf('?trials=off'))
    expect(result.current).toMatchObject({ look: 'thumb', isTrying: false })
    act(() => readTrialsOf('?trials=on'))
    expect(result.current).toMatchObject({ look: 'thumb', isTrying: true })
  })

  it('shows the first look where the browser refuses to keep anything', () => {
    const refuse = () => { throw new DOMException('refused', 'SecurityError') }
    const spies = (['getItem', 'setItem', 'removeItem'] as const).map((name) => vi.spyOn(Storage.prototype, name).mockImplementation(refuse))
    readTrialsOf('?trials=on')
    const result = trial()
    act(() => result.current.setLook('ink'))
    expect(result.current).toMatchObject({ look: 'thumb', isTrying: false })
    readTrialsOf('?trials=off')
    for (const spy of spies) spy.mockRestore()
  })

  it('shows the first look for one that is no longer tried', () => {
    readTrialsOf('?trials=on')
    window.localStorage.setItem('agency.trial.choice', 'gone')
    expect(trial().current.look).toBe('thumb')
  })
})
