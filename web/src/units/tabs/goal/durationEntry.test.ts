import fc from 'fast-check'
import { formatDuration, type DurationUnits } from '../../../trends/formatDuration'
import { durationSeconds } from './durationEntry'

const EN: DurationUnits = { minute: 'm', hour: 'h', day: 'd' }
const JA: DurationUnits = { minute: '分', hour: '時間', day: '日' }

describe('a duration as the card writes it, read as seconds', () => {
  it.each([
    ['2d', '172800'], ['1d', '86400'], ['0.5d', '43200'], ['1.5h', '5400'], ['36h', '129600'], ['45m', '2700'], ['0m', '0'], ['0d', '0'],
    ['1h30m', '5400'], ['1h 30m', '5400'], ['1d12h', '129600'], ['1d 2h 3m', '93780'], ['1d3m', '86580'], [' 2d ', '172800'], ['2D', '172800'], ['2 d', '172800'],
    ['0.1m', '6'], ['1.1h', '3960'], ['0.3h', '1080'], ['0.0001h', '0.36'], ['−2h', '-7200'], ['-2h', '-7200'], ['− 2h', '-7200'], ['-0m', '0'],
  ])('%j is %s seconds', (text, seconds) => {
    expect(durationSeconds(text, EN)).toBe(seconds)
  })

  it('reads the Japanese units of the card, and the plain letters too', () => {
    expect(durationSeconds('2日', JA)).toBe('172800')
    expect(durationSeconds('1.5時間', JA)).toBe('5400')
    expect(durationSeconds('45分', JA)).toBe('2700')
    expect(durationSeconds('1時間30分', JA)).toBe('5400')
    expect(durationSeconds('1日 12時間', JA)).toBe('129600')
    expect(durationSeconds('2d', JA)).toBe('172800')
    expect(durationSeconds('2日', EN)).toBeUndefined()
  })

  it.each(['', ' ', '172800', '2', '2.5', 'd', '2dd', '2 days', '1h2h', '30m1h', '1m1d', '1.h', '.5h', '2d!', '2d 3', '1,5h', '--2d', '2d-1h', '+2d', '2s', '1e3m', '１d', 'NaNm', 'Infinityd'])('%j is none', (text) => {
    expect(durationSeconds(text, EN)).toBeUndefined()
  })

  it('is none for a span the definition cannot hold: 15 integer digits at most', () => {
    expect(durationSeconds('1000000000000d', EN)).toBeUndefined()
    expect(durationSeconds('99999999999999999999d', EN)).toBeUndefined()
    expect(durationSeconds('9999999999d', EN)).toBe('863999999913600')
  })

  it('is the definition’s own form: at most 6 digits after the dot and none at its end', () => {
    expect(durationSeconds('0.000000001m', EN)).toBe('0')
    expect(durationSeconds('0.0000001m', EN)).toBe('0.000006')
    expect(durationSeconds('0.00001m', EN)).toBe('0.0006')
    expect(durationSeconds('1.123456789h', EN)).toBe('4044.44444')
  })

  // The card rounds what it writes (47.5h is `48h`), so the text it writes may be another span than the one it wrote, and then the card writes that span in
  // another unit (`48h` is 2 days, `2d`). The span the sheet reads from the card's text is one the card writes back as the same span.
  it.each([['en', EN], ['ja', JA]] as const)('reads the card’s text (%s) as a span that the card writes back as the same span', (_locale, units) => {
    fc.assert(fc.property(fc.integer({ min: 0, max: 400 * 86400 }), (seconds) => {
      const read = durationSeconds(formatDuration(seconds, units), units)
      expect(read).toBeDefined()
      expect(durationSeconds(formatDuration(Number(read), units), units)).toBe(read)
    }))
  })

  it.each([[60, '1m'], [2700, '45m'], [3600, '1h'], [5400, '1.5h'], [36000, '10h'], [129600, '36h'], [172800, '2d'], [216000, '2.5d'], [864000, '10d']])(
    'reads the card’s text of %i seconds (%s) as those seconds when the card writes them exactly', (seconds, text) => {
      expect(formatDuration(seconds, EN)).toBe(text)
      expect(durationSeconds(text, EN)).toBe(String(seconds))
    })

  it('reads each of its terms as that many of the unit, whatever the other terms are', () => {
    fc.assert(fc.property(fc.integer({ min: 0, max: 999 }), fc.integer({ min: 0, max: 999 }), fc.integer({ min: 0, max: 999 }), (days, hours, minutes) => {
      expect(durationSeconds(`${days}d${hours}h${minutes}m`, EN)).toBe(String(days * 86400 + hours * 3600 + minutes * 60))
    }))
  })
})
