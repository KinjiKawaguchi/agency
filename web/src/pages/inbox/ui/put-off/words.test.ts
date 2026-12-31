import { en } from '@/i18n/en'
import { createFormatters } from '@/i18n/format'
import { timestampOf } from '@/shared/signed-text'
import { heldWords, timeWord } from './words'

const now = new Date(2026, 10, 24, 14, 0)
const fmt = createFormatters('en', () => now.getTime())
const at = (day: number, hour: number) => timestampOf(new Date(2026, 10, day, hour, 0))

describe('the moment a request comes back', () => {
  it('is said by the name of today and tomorrow, and by the date of any other day', () => {
    expect(timeWord(en, fmt, at(24, 17), now)).toBe(en.putOff.today(fmt.clock(at(24, 17))))
    expect(timeWord(en, fmt, at(25, 9), now)).toBe(en.putOff.tomorrow(fmt.clock(at(25, 9))))
    expect(timeWord(en, fmt, at(30, 9), now)).toBe(fmt.dateTime(at(30, 9)))
  })

  it('is said as unknown where it cannot be read', () => {
    expect(timeWord(en, fmt, 'soon', now)).toBe(fmt.dateTime('soon'))
  })

  it('is said in a list, or that no time was set', () => {
    expect(heldWords(en, fmt, { at: at(24, 13), until: at(25, 9) }, now)).toBe(en.putOff.heldUntil(timeWord(en, fmt, at(25, 9), now)))
    expect(heldWords(en, fmt, { at: at(24, 13) }, now)).toBe(en.putOff.held)
  })
})
