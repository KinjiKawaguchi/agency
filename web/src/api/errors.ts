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
  /** The place a refusal of a claim names to sign out (`ClaimRefused.signOut`), as the node wrote it: not yet checked as a place to follow. */
  readonly signOut: string | undefined
  /** The `code` of a 400, a 403, a 404 or a 409 (docs/protocol.md, "Refusals"), as the node wrote it: a text, since a newer node may give one this client does not know (`knownRefusalCode`). */
  readonly code: string | undefined

  constructor(message: string, status: number, retryAfterSeconds?: number, signOut?: string, code?: string) {
    super(message)
    this.name = 'ApiError'
    this.status = status
    this.retryAfterSeconds = retryAfterSeconds
    this.signOut = signOut
    this.code = code
  }
}

/**
 * A file of the page that did not come, such as the one that reads an answer: it says nothing of the node. It is a `TypeError`, as a failed `import()` and a failed `fetch` are, so that what is
 * tried again after those is tried again after this.
 */
export class FilesLostError extends TypeError {
  constructor(message = 'A file of the page did not come', options?: ErrorOptions) {
    super(message, options)
    this.name = 'FilesLostError'
  }
}
