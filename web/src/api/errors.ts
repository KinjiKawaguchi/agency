/**
 * An error from the node, carrying the status so callers can tell them apart: 404 is gone (or not served),
 * 409 is a refusal by the team's node, and a runtime's own 400 and 404 pass through unchanged.
 */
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

/** HTTP statuses that mean the node or the way to it was busy, not that it refused: a call that got one is tried again. */
export const RETRIED_STATUSES: readonly number[] = [408, 425, 429]
