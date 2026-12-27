import { fetchInbox } from '@/pages/inbox'

/** Whether an address opens the inbox: its own, or the root, which leads there. */
export const opensInbox = (path: string): boolean => ['', '/desk'].includes(path.replace(/\/+$/, ''))

/** A fetch that fails is not told here: the page asks again when it is opened, and says it if that fails too. */
const fetchAhead = (): void => void fetchInbox().catch(() => undefined)

/**
 * Asks for the inbox before the app is drawn. Where the address opens it, at once, so that its files come while the viewer and the teams are read. Elsewhere, once the page has loaded:
 * a tab that is open can then show the inbox, and take a decision, though the connection is gone by the time it is opened there.
 */
export function askForInbox(): void {
  if (opensInbox(window.location.pathname) || document.readyState === 'complete') fetchAhead()
  else window.addEventListener('load', fetchAhead, { once: true })
}
