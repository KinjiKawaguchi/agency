// What the owner has been shown of a request's explanation, so that a change is shown before they decide (protocol.md, "Rich requests": the runtime may replace an explanation while a
// request is open, and the signature does not cover what the owner read). The explanation shown when the request was opened, or when the owner last said they had read the new one,
// is the one decisions are made on; while the current one is not that one, deciding is held, and the first send after the owner has read the new one is confirmed whatever the setting
// of the confirmation says. The iPhone keeps the same (`ExplanationWatch`), and the same words.

export interface ExplanationWatch {
  /** The key (`explanationKey`) of the explanation the owner was shown. */
  readonly seen: string
  /** The owner has read a changed explanation: the next send is confirmed, even when the confirmation is turned off. */
  readonly isConfirmationForced: boolean
}

export const watchSeeing = (key: string): ExplanationWatch => ({ seen: key, isConfirmationForced: false })

/** Whether the explanation now is not the one the owner was shown: it was rewritten, or one appeared or went. */
export const isHeld = (watch: ExplanationWatch, key: string): boolean => watch.seen !== key

/** "I have read it": the explanation now is the one decisions are made on, and the next send is confirmed. Saying so of what has not changed forces nothing. */
export const acknowledged = (watch: ExplanationWatch, key: string): ExplanationWatch => (watch.seen === key ? watch : { seen: key, isConfirmationForced: true })

/** The confirmation was asked for: what is left of the setting is what the owner chose. */
export const confirmationShown = (watch: ExplanationWatch): ExplanationWatch => (watch.isConfirmationForced ? { ...watch, isConfirmationForced: false } : watch)
