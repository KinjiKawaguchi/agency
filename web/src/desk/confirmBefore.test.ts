// @vitest-environment jsdom
import { setConfirmBefore, shouldConfirm } from './confirmBefore'

describe('whether a decision is confirmed before it is signed', () => {
  it('follows the setting, and is asked for by what changed since it was last read whatever the setting says', () => {
    expect(shouldConfirm(true)).toBe(true)
    expect(shouldConfirm(false)).toBe(false)
    expect(shouldConfirm(false, true)).toBe(true)
    expect(shouldConfirm(true, true)).toBe(true)
  })

  it('is kept as one value, which is on until it is turned off and on again by turning it on', () => {
    setConfirmBefore(false)
    expect(window.localStorage.getItem('agency.inbox.confirmBefore')).toBe('off')
    setConfirmBefore(true)
    expect(window.localStorage.getItem('agency.inbox.confirmBefore')).toBeNull()
  })
})
