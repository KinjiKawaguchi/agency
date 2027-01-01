import type { Messages } from '../i18n/en'
import { ApiError, FilesLostError, RETRIED_STATUSES } from './errors'
import { SignInExpiredError } from './session'

/** What to tell the viewer where a call to the node failed. The banner above the page already says the sign-in expired and offers to renew it. */
export const failureText = (t: Messages, error: Error): string =>
  error instanceof SignInExpiredError ? t.app.signInExpired.nothingToShow
    : error instanceof FilesLostError ? t.app.pageLoad.partFailed
      : !(error instanceof ApiError) ? t.app.unreachable
        : error.status >= 400 && error.status < 500 && !RETRIED_STATUSES.includes(error.status) ? t.app.refused
          : t.app.couldNotAnswer

/**
 * Why a chat, or the list of them, could not be read. A node that gave no answer is the home node out of reach, said in the words of the chats' sample; an answer it
 * did give, a sign-in that expired, and a file of the page that did not come keep their own words, since what to do next differs.
 */
export const chatFailureText = (t: Messages, error: Error): string =>
  error instanceof ApiError || error instanceof SignInExpiredError || error instanceof FilesLostError ? failureText(t, error) : t.app.pageLoad.unreachable
