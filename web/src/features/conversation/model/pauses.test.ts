import { isAfterPause } from './pauses'

describe('the time that is said after a pause', () => {
  it('is said of the first entry shown', () => {
    expect(isAfterPause('2026-11-29T12:00:00Z', undefined)).toBe(true)
  })

  it.each([
    ['2026-11-29T12:59:59Z', false],
    ['2026-11-29T13:00:00Z', true],
    ['2026-11-30T12:00:00Z', true],
    // An entry this browser keeps may be older than the node’s last one: that is no pause.
    ['2026-11-29T11:00:00Z', false],
  ])('is said from an hour on: %s after 12:00 is %s', (at, isSaid) => {
    expect(isAfterPause(at, '2026-11-29T12:00:00Z')).toBe(isSaid)
  })

  it('is said where either time cannot be read', () => {
    expect(isAfterPause('soon', '2026-11-29T12:00:00Z')).toBe(true)
    expect(isAfterPause('2026-11-29T12:00:00Z', 'soon')).toBe(true)
  })
})
