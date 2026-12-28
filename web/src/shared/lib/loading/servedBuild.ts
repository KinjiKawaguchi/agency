import { fetchServedPage } from '../../../api/client'

/**
 * What the node was found to serve when files did not come: `newer` only where it serves another build than this tab runs, `same` where it serves this one,
 * `unreadable` where it answered and no build can be told from the answer, `silent` where nothing answered (no connection, too long, a sign-in elsewhere).
 */
export type Served = 'newer' | 'same' | 'unreadable' | 'silent'

const TIME_LIMIT_MS = 5000

/** The one script a built page starts from. Its name carries a hash of what is in it, so another name is another build; nothing for a page with none or several. */
function entryOf(page: Document): string | null {
  const scripts = page.querySelectorAll('script[type="module"][src^="/assets/"]')
  return scripts.length === 1 ? (scripts[0]?.getAttribute('src') ?? null) : null
}

// The page the node serves carries its write token: only the name of its script leaves this function, and neither the text nor the document is kept or logged.
async function ask(): Promise<Served> {
  let response: Response
  try {
    response = await fetchServedPage(AbortSignal.timeout(TIME_LIMIT_MS))
  } catch {
    return 'silent'
  }
  if (!response.ok) return 'unreadable'
  try {
    const theirs = entryOf(new DOMParser().parseFromString(await response.text(), 'text/html'))
    const mine = entryOf(document)
    if (theirs === null || mine === null) return 'unreadable'
    return theirs === mine ? 'same' : 'newer'
  } catch {
    return 'unreadable'
  }
}

let asking: Promise<Served> | undefined

/** Asked once by all who ask while the answer is on its way: parts of a page that fail together share it. */
export function servedBuild(): Promise<Served> {
  asking ??= ask().finally(() => {
    asking = undefined
  })
  return asking
}
