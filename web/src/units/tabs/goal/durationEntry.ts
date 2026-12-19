import { DAY_SECONDS, HOUR_SECONDS, MINUTE_SECONDS } from '../../../trends/time'
import type { DurationUnits } from '../../../trends/formatDuration'

/** The most a target's figure may be: the definition holds at most 15 integer digits. */
const LIMIT = 1e15

const escaped = (word: string): string => word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

/** One term of a duration: a number (with an optional fraction) and one of the unit's words, the screen's own (`2日`) or the plain letter (`2d`), with no space needed between. */
const term = (words: readonly string[]): string => `(?:(\\d+(?:\\.\\d+)?)\\s*(?:${[...new Set(words)].map(escaped).join('|')}))?`

/** The definition's decimal text of a figure: at most 6 digits after the dot, none at its end, never `-0`. */
function decimalText(figure: number): string | undefined {
  const rounded = Math.round(figure * 1e6) / 1e6
  if (!Number.isFinite(rounded) || Math.abs(rounded) >= LIMIT) return undefined
  return rounded.toFixed(6).replace(/\.?0+$/, '')
}

/**
 * A duration as the card writes it (`2d`, `1.5h`, `45m`; in Japanese `2日`, `1.5時間`, `45分`), or its terms together (`1h30m`, `1 d 12 h`), read as the definition's
 * number of seconds, or `undefined` for text that is none: a bare number, a unit twice or out of order, any other word. A `-` or `−` in front makes it negative, as the
 * card shows a span below zero.
 */
export function durationSeconds(text: string, units: DurationUnits): string | undefined {
  const written = text.trim()
  const sign = /^[-−]/.test(written) ? -1 : 1
  const body = written.replace(/^[-−]\s*/, '')
  const pattern = new RegExp(`^${term([units.day, 'd'])}\\s*${term([units.hour, 'h'])}\\s*${term([units.minute, 'm'])}$`, 'i')
  const matched = pattern.exec(body)
  if (matched === null || matched.slice(1).every((part) => part === undefined)) return undefined
  const seconds = [DAY_SECONDS, HOUR_SECONDS, MINUTE_SECONDS].map((size, index) => (matched[index + 1] === undefined ? 0 : Number(matched[index + 1]) * size))
  return decimalText(sign * seconds.reduce((sum, part) => sum + part, 0))
}
