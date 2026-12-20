import type { DurationUnits } from './formatDuration'
import { DAY_SECONDS, HOUR_SECONDS, MINUTE_SECONDS } from './time'

/** A sum of this many seconds or more is none: the definition holds at most 15 integer digits. */
const LIMIT = 10n ** 15n
const MICRO = 10n ** 6n

const escaped = (word: string): string => word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

/** One term of a duration: ASCII digits with an optional fraction, then the unit in the screen's own word (`2日`) or as the plain letter (`2d`). */
const term = (words: readonly string[]): string => `(?:([0-9]+(?:\\.[0-9]+)?)[ \\t]*(?:${[...new Set(words)].map(escaped).join('|')}))?`

/** A figure written with digits as its digits and the number of places after the point: `1.5` is 15 and 1. */
function scaled(figure: string): { digits: bigint; places: number } {
  const point = figure.indexOf('.')
  const places = point < 0 ? 0 : figure.length - point - 1
  return { digits: BigInt(figure.replace('.', '')), places }
}

/** The text of a number of millionths of a second: a whole number, and a fraction of at most 6 digits that does not end in 0. */
function secondsText(micro: bigint): string {
  const fraction = (micro % MICRO).toString().padStart(6, '0').replace(/0+$/, '')
  return `${micro / MICRO}${fraction === '' ? '' : `.${fraction}`}`
}

/**
 * A duration as the card writes it (`2d`, `1.5h`, `45m`; in Japanese `2日`, `1.5時間`, `45分`), or its terms together (`1h30m`, `1d 12h`), read as the definition's
 * number of seconds, or `undefined` for text that is none: a bare number, a unit twice or out of order, any other word. A `-` or `−` in front makes it negative, as the
 * card shows a span below zero. The grammar and its cases are `testdata/duration-texts.json`, which every client's reader reads: spaces and tabs only between the parts,
 * the sum exact and rounded half up to a millionth of a second.
 */
export function durationSeconds(text: string, units: DurationUnits): string | undefined {
  const written = text.replace(/^[ \t]+|[ \t]+$/g, '')
  const isNegative = /^[-−]/.test(written)
  const body = written.replace(/^[-−]/, '')
  const pattern = new RegExp(`^${term([units.day, 'd'])}[ \\t]*${term([units.hour, 'h'])}[ \\t]*${term([units.minute, 'm'])}$`, 'i')
  const matched = pattern.exec(body)
  if (matched === null || matched.slice(1).every((part) => part === undefined)) return undefined
  const terms = [DAY_SECONDS, HOUR_SECONDS, MINUTE_SECONDS].flatMap((size, index) => {
    const part = matched[index + 1]
    return part === undefined ? [] : [{ ...scaled(part), size: BigInt(size) }]
  })
  const places = Math.max(...terms.map((one) => one.places))
  const scale = 10n ** BigInt(places)
  const total = terms.reduce((sum, one) => sum + one.digits * one.size * 10n ** BigInt(places - one.places), 0n)
  const micro = (2n * total * MICRO + scale) / (2n * scale)
  if (micro >= LIMIT * MICRO) return undefined
  return isNegative && micro !== 0n ? `-${secondsText(micro)}` : secondsText(micro)
}
