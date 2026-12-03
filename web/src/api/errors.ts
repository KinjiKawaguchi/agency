/**
 * An error from the node, carrying the status so callers can tell them apart: 404 is gone (or not served),
 * 409 is a refusal by the team's node, and a runtime's own 400 and 404 pass through unchanged.
 */
/** HTTP statuses of a node or a way to it that was busy, not of a refusal: a call is tried again (the outbox does), and a screen says the node could not answer. */
export const RETRIED_STATUSES: readonly number[] = [408, 425, 429]

export class ApiError extends Error {
  readonly status: number
  /** How many seconds the node asked to wait before trying again (`Retry-After`), when it did. */
  readonly retryAfterSeconds: number | undefined

  constructor(message: string, status: number, retryAfterSeconds?: number) {
    super(message)
    this.name = 'ApiError'
    this.status = status
    this.retryAfterSeconds = retryAfterSeconds
  }
}
