import { durationUnitOf, formatDuration } from './duration'

const units = { minute: 'm', hour: 'h', day: 'd' }

describe('formatDuration', () => {
  it('uses minutes under an hour, hours under two days, and days above', () => {
    expect(formatDuration(0, units)).toBe('0m')
    expect(formatDuration(45 * 60, units)).toBe('45m')
    expect(formatDuration(5400, units)).toBe('1.5h')
    expect(formatDuration(12 * 3600, units)).toBe('12h')
    expect(formatDuration(36 * 3600, units)).toBe('36h')
    expect(formatDuration(3 * 86_400, units)).toBe('3d')
    expect(formatDuration(5 * 86_400 + 43_200, units)).toBe('5.5d')
  })
})

describe('durationUnitOf', () => {
  it('is minutes under an hour, hours up to two days, and days above', () => {
    expect([0, 3599, 3600, 2 * 86_400, 2 * 86_400 + 1].map((most) => durationUnitOf(most, units))).toEqual([
      { size: 60, label: 'm' }, { size: 60, label: 'm' }, { size: 3600, label: 'h' }, { size: 3600, label: 'h' }, { size: 86_400, label: 'd' },
    ])
  })
})
