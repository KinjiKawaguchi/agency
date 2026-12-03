/**
 * An error from the node, carrying the status so callers can tell them apart: 404 is gone (or not served),
 * 409 is a refusal by the team's node, and a runtime's own 400 and 404 pass through unchanged.
 */
export class ApiError extends Error {
  readonly status: number
  /** How many seconds the node asked to wait before trying again (`Retry-After`), when it did. */
  readonly retryAfterSeconds: number | undefined
  /** The place a refusal of a claim names to sign out (`ClaimRefused.signOut`), as the node wrote it: not yet checked as a place to follow. */
  readonly signOut: string | undefined

  constructor(message: string, status: number, retryAfterSeconds?: number, signOut?: string) {
    super(message)
    this.name = 'ApiError'
    this.status = status
    this.retryAfterSeconds = retryAfterSeconds
    this.signOut = signOut
  }
}
