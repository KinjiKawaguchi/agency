import { onDemand } from '@/shared/lib/loading'
import { signingNow } from './signing'

/** That answers were held back as the page went away, and were not sent. */
export const unsentNotice = onDemand(async () => (await import('./UnsentNotice')).UnsentNotice)

/** Where titles were kept with no word of whose they are: they are told to nobody. */
const OF_NOBODY = 'agency.heldAnswers'

/** Where this tab keeps the titles of the requests to which an account's answers are held back, so that a page that was reloaded can say that they were not sent. Nothing of the answers themselves is in it. */
export const heldKeyOf = (account: string): string => `agency.heldAnswers.${account}`

const isTitles = (value: unknown): value is readonly string[] => Array.isArray(value) && value.every((one) => typeof one === 'string')

/** The titles of what this account gave and was not sent as an earlier page of this tab, or its own stay on this one, ended; once: they are not kept after this. While the page signs an answer of the account, the note is for a reload. */
export function takeUnsent(account: string): readonly string[] {
  if (signingNow().some((one) => one.account === account)) return []
  const titles = readHeld(account)
  if (titles.length > 0) window.sessionStorage.removeItem(heldKeyOf(account))
  return titles
}

export function readHeld(account: string): readonly string[] {
  try {
    window.sessionStorage.removeItem(OF_NOBODY)
    const kept: unknown = JSON.parse(window.sessionStorage.getItem(heldKeyOf(account)) ?? '[]')
    return isTitles(kept) ? kept : []
  } catch {
    return []
  }
}
