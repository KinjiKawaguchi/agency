import { describe, expect, it } from 'vitest'
import { members as en } from '@/i18n/en/members'
import { members as ja } from '@/i18n/ja/members'
import { createFormatters } from '@/i18n/format'
import { deviceAge } from './deviceAge'

const NOW = Date.parse('2026-12-30T12:00:00Z')
const DAY = 86_400_000
const at = (days: number) => new Date(NOW + days * DAY).toISOString()

describe('device age', () => {
  it.each([
    ['en', en, '6 days ago', '2 weeks ago', '3 months ago', 'in 1 week'],
    ['ja', ja, '6日前', '2週間前', '3か月前', '1週間後'],
  ] as const)('shows short and long spans in %s', (locale, text, days, weeks, months, future) => {
    const { relative } = createFormatters(locale, () => NOW)
    const age = (iso: string) => deviceAge(iso, relative, text.deviceAge, NOW)
    expect([age(at(-6)), age(at(-15)), age(at(-86)), age(at(7))]).toEqual([days, weeks, months, future])
    expect(age('2026-02-30T12:00:00Z')).toBe(relative('2026-02-30T12:00:00Z', ''))
  })
})
