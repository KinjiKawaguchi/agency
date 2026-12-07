import { SignInExpiredError } from '../../../api/session'
import { CannotSignError } from '../../../device/useDecide'
import type { useI18n } from '../../../i18n'
import '../../../i18n/areas/tickets'

/** The words of a failure to sign or to keep a decision, for the toast that says it. Apart from the senders, so that what only says it does not load them. */
export function failureOfSigning(t: ReturnType<typeof useI18n>['t'], failure: unknown): string {
  if (failure instanceof SignInExpiredError) return t.app.signInExpired.message
  if (failure instanceof CannotSignError) return failure.reason === 'unsupported' ? t.desk.paper.cannotSign.unsupported : t.desk.paper.cannotSign.prompt
  return t.tickets.set.notSent
}
