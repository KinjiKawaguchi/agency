/** What a test result says of the attempt that just failed. */
interface AttemptOf {
  name: string
  result?: { retryCount?: number; errors?: ReadonlyArray<{ message?: string; stack?: string }> }
}

/** The most characters of an error's message that are kept: an assertion on the page dumps the whole page after its first lines. */
export const LONGEST_MESSAGE = 400
/** The most characters of the page's words that are kept. */
export const LONGEST_PAGE = 900

/** What on a page says where a test stood: its headings, links, buttons (and whether each is off), labels and notices. */
const SAYING = 'h1, h2, h3, a, button, label, [role="alert"], [role="status"], [role="note"]'

/** The words of the page a test left, one per heading, link, button, label and notice, with `(off)` after a button that is disabled. */
export function pageOf(root: ParentNode): string {
  const words = [...root.querySelectorAll(SAYING)]
    .map((element) => `${(element.textContent ?? '').replace(/\s+/g, ' ').trim()}${element.matches(':disabled') ? ' (off)' : ''}`)
    .filter((word) => word !== '' && word !== ' (off)')
  const joined = words.join(' | ')
  return joined.length > LONGEST_PAGE ? `${joined.slice(0, LONGEST_PAGE)} …` : joined
}

/** The place in a test file where an error came through, as `file:line:column`, taken from its stack. */
const placeOf = (stack: string | undefined): string | undefined => /([^\s()]+\.test\.tsx?:\d+:\d+)/.exec(stack ?? '')?.[1]

/**
 * The words that say why one attempt of a test failed, and what its page said then. CI runs a failing test again (see vitest.config.ts) and
 * shows only that it passed on a retry, so without this the reason it failed the first time is gone. Vitest keeps every attempt's error in
 * the result, oldest first: the one that just failed is the last.
 */
export function failedAttempt(task: AttemptOf, page = ''): string {
  const errors = task.result?.errors ?? []
  const error = errors[errors.length - 1]
  const message = error?.message ?? 'no message'
  const kept = message.length > LONGEST_MESSAGE ? `${message.slice(0, LONGEST_MESSAGE)} …` : message
  const place = placeOf(error?.stack)
  return `Failed attempt ${(task.result?.retryCount ?? 0) + 1} of "${task.name}"${place === undefined ? '' : ` at ${place}`}:\n${kept}${page === '' ? '' : `\nThe page then: ${page}`}`
}
