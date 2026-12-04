import type { Messages } from '../i18n/en'
import { ApiError, RETRIED_STATUSES } from './errors'
import { SignInExpiredError } from './session'

/** What to tell the viewer where a call to the node failed. The banner above the page already says the sign-in expired and offers to renew it. */
export const failureText = (t: Messages, error: Error): string =>
  error instanceof SignInExpiredError ? t.app.signInExpired.nothingToShow
    : !(error instanceof ApiError) ? t.app.unreachable
      : error.status >= 400 && error.status < 500 && !RETRIED_STATUSES.includes(error.status) ? t.app.refused
        : t.app.couldNotAnswer
