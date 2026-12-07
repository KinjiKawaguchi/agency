// What a screen has of a read of the node: nothing yet, part of it, a failure, or all of it. A count and an empty line ("no requests", "no tasks") are true only of
// the whole, so only `complete` has a `value`; the part a `partial` holds is `readSoFar`, a name that says it is not the whole. A screen that draws a count or an
// empty line from anything but `complete` does not type-check, and the rule in `readingRule.ts` keeps the reads from skipping the type.

/** A part of a read that is not yet whole, and why. */
export interface Missing<Part = string> {
  part: Part
  /** `loading`: not answered yet. `unreadable`: the read failed. `partial`: answered, but the answer says it is cut. */
  state: 'loading' | 'unreadable' | 'partial'
  why?: string
}

/** A read that failed: which part (when the read has parts), the words of the failure, and the failure itself for a screen that tells one kind from another (403 from 503). */
export interface Failure<Part = string> {
  part?: Part
  why: string
  cause?: unknown
}

export type Reading<T, Part = string> =
  | { status: 'loading' }
  | { status: 'partial'; readSoFar: T; missing: readonly Missing<Part>[] }
  | { status: 'unreadable'; failures: readonly Failure<Part>[] }
  | { status: 'complete'; value: T; refreshFailed?: string }

export const loading = <T, Part = string>(): Reading<T, Part> => ({ status: 'loading' })
export const complete = <T, Part = string>(value: T, refreshFailed?: string): Reading<T, Part> => ({ status: 'complete', value, ...(refreshFailed === undefined ? {} : { refreshFailed }) })
export const partial = <T, Part = string>(readSoFar: T, missing: readonly Missing<Part>[]): Reading<T, Part> => ({ status: 'partial', readSoFar, missing })
export const unreadable = <T, Part = string>(failures: readonly Failure<Part>[]): Reading<T, Part> => ({ status: 'unreadable', failures })

/** A number that is the whole's: only a `complete` reading has one. Anything else is `undefined`, which a screen draws as a placeholder (`Skeleton`), never as 0. */
export function countOf<T, Part>(reading: Reading<T, Part>, count: (value: T) => number): number | undefined {
  return reading.status === 'complete' ? count(reading.value) : undefined
}

/** The failure of a reading as an error, for a screen that tells one kind from another (403 from 503). */
export const errorOf = (failures: readonly Failure[]): Error => {
  const first = failures[0]
  return first?.cause instanceof Error ? first.cause : new Error(first?.why ?? 'the read failed')
}

/** What a reading holds of the whole, for a screen that acts only on an answer it has: only a `complete` reading has one, and the rest is `undefined`, which the screen takes as "not known", never as none. */
// Stryker disable next-line ConditionalExpression: a reading that is not complete has no `value`, so it is `undefined` either way; the check is what the types need.
export const completeOf = <T, Part>(reading: Reading<T, Part>): T | undefined => (reading.status === 'complete' ? reading.value : undefined)

/** The same reading with its content worked on: the whole of a `complete`, what was read of a `partial`. `loading` and `unreadable` have none. */
export function mapReading<T, U, Part>(reading: Reading<T, Part>, map: (content: T) => U): Reading<U, Part> {
  switch (reading.status) {
    case 'complete':
      return complete(map(reading.value), reading.refreshFailed)
    case 'partial':
      return partial(map(reading.readSoFar), reading.missing)
    case 'loading':
      return loading()
    case 'unreadable':
      return unreadable(reading.failures)
  }
}

/**
 * The reading of a read that has parts (a team each, an answer each): whole only when every part is. Some parts read and the rest not is `partial`, naming each
 * part that is missing and why; no part read is `loading` while any part is still being asked, and `unreadable` once every part has failed. A read of no parts is
 * whole (there is nothing to wait for), so "no teams" is said of an org that has none, and of nothing else.
 */
export function readingOfParts<Part, T>(parts: readonly { part: Part; reading: Reading<T> }[]): Reading<readonly { part: Part; value: T }[], Part> {
  const read: { part: Part; value: T }[] = []
  const missing: Missing<Part>[] = []
  const failures: Failure<Part>[] = []
  let isAsking = false
  for (const { part, reading } of parts) {
    switch (reading.status) {
      case 'complete':
        read.push({ part, value: reading.value })
        break
      case 'partial':
        read.push({ part, value: reading.readSoFar })
        missing.push({ part, state: 'partial' })
        break
      case 'loading':
        isAsking = true
        missing.push({ part, state: 'loading' })
        break
      case 'unreadable':
        failures.push(...reading.failures.map((failure): Failure<Part> => ({ ...failure, part })))
        missing.push({ part, state: 'unreadable', ...(reading.failures[0] === undefined ? {} : { why: reading.failures[0].why }) })
        break
    }
  }
  if (missing.length === 0) return complete(read)
  if (read.length === 0) return isAsking ? loading() : unreadable(failures)
  return partial(read, missing)
}
