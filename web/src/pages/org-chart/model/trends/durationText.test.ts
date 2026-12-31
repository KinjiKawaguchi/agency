import fc from 'fast-check'
import { describe, expect, test } from 'vitest'
import table from '../../../../../../testdata/duration-texts.json' with { type: 'json' }
import { durationUnits as en } from '@/i18n/en/durationUnits'
import { durationUnits as ja } from '@/i18n/ja/durationUnits'
import { formatDuration, type DurationUnits } from './formatDuration'
import { durationSeconds } from './durationText'

/**
 * What a duration written as the card writes it reads as: `testdata/duration-texts.json` is the table every client's reader reads (the Android app's tests read it too),
 * so that the readers cannot drift. It was made by a reader of its own (decimal arithmetic), not by this one.
 */
const UNITS: Record<string, DurationUnits> = { en, ja }
const reads = table.reads as { units: string; text: string; seconds: string }[]
const refuses = table.refuses as { units: string; text: string }[]

describe('the table of duration texts', () => {
  test('has its unit words the same as the catalogs', () => {
    expect(table.units).toEqual({ en, ja })
  })

  test.each(reads.map((one) => [one.units, JSON.stringify(one.text), one.text, one.seconds] as const))('reads (%s) %s as %s seconds', (units, _shown, text, seconds) => {
    expect(durationSeconds(text, UNITS[units] as DurationUnits)).toBe(seconds)
  })

  test.each(refuses.map((one) => [one.units, JSON.stringify(one.text), one.text] as const))('reads (%s) %s as none', (units, _shown, text) => {
    expect(durationSeconds(text, UNITS[units] as DurationUnits)).toBeUndefined()
  })

  test('has a case for each locale, for a read and for a refusal, and no read twice', () => {
    expect(new Set(reads.map((one) => one.units))).toEqual(new Set(['en', 'ja']))
    expect(new Set(refuses.map((one) => one.units))).toEqual(new Set(['en', 'ja']))
    const keys = reads.map((one) => `${one.units}/${one.text}`)
    expect(new Set(keys).size).toBe(keys.length)
  })
})

describe('a duration as the card writes it', () => {
  // The card rounds what it writes (47.5h is `48h`), so the text it writes may be another span than the one it wrote, and then the card writes that span in
  // another unit (`48h` is 2 days, `2d`). The span the sheet reads from the card's text is one the card writes back as the same span.
  test.each([['en', en], ['ja', ja]] as const)('reads as a span that the card writes back as the same span (%s)', (_locale, units) => {
    fc.assert(fc.property(fc.integer({ min: 0, max: 400 * 86400 }), (seconds) => {
      const read = durationSeconds(formatDuration(seconds, units), units)
      expect(read).toBeDefined()
      expect(durationSeconds(formatDuration(Number(read), units), units)).toBe(read)
    }))
  })

  test.each([[60, '1m'], [2700, '45m'], [3600, '1h'], [5400, '1.5h'], [36000, '10h'], [129600, '36h'], [172800, '2d'], [216000, '2.5d'], [864000, '10d']])(
    'reads the card’s text of %i seconds (%s) as those seconds when the card writes them exactly', (seconds, text) => {
      expect(formatDuration(seconds, en)).toBe(text)
      expect(durationSeconds(text, en)).toBe(String(seconds))
    })

  test('reads each of its terms as that many of the unit, whatever the other terms are', () => {
    fc.assert(fc.property(fc.integer({ min: 0, max: 999 }), fc.integer({ min: 0, max: 999 }), fc.integer({ min: 0, max: 999 }), (days, hours, minutes) => {
      expect(durationSeconds(`${days}d${hours}h${minutes}m`, en)).toBe(String(days * 86400 + hours * 3600 + minutes * 60))
    }))
  })
})
