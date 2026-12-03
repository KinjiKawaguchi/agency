import { instantOf } from '../i18n/instant'

/**
 * How old a signed decision may be, in seconds: the protocol's `MAX_AGE_SECONDS` (docs/protocol.md, "the receiving node applies an envelope only after checking … expiry (7 days after
 * it was made …)"). The receiver refuses an envelope older than this, and the sending node does not send one; `expiry.test.ts` reads the constant from `agency-proto` and fails if
 * this one differs.
 */
export const ENVELOPE_MAX_AGE_SECONDS = 7 * 24 * 60 * 60

/**
 * Whether a decision signed at `madeAt` is older than the protocol allows at `nowMs`, so that sending it would only be refused. The node counts whole seconds and refuses an age
 * above the limit; a time that cannot be read is not old: the node decides. The device's clock is the one the decision was made by, so most of a skew cancels, and a clock that runs
 * ahead gives a discard for a decision that was still valid, which keeps what the person wrote.
 */
export function isPastMaxAge(madeAt: string, nowMs: number): boolean {
  const made = instantOf(madeAt)
  if (made === undefined) return false
  return Math.trunc((nowMs - made) / 1000) > ENVELOPE_MAX_AGE_SECONDS
}
