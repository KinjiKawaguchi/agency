/** How long to wait before each request for a stylesheet that did not arrive, in milliseconds. The first is made at once: a network that has just changed answers the next request. */
const WAITS = [0, 400, 1200]

/** How long the first draw waits for them at the most, in milliseconds: a request may stay without an answer for as long as the browser lets it. */
const LONGEST = 3000

const wait = (milliseconds: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, milliseconds))

/** Whether a stylesheet is there. Of one that failed, some browsers give no sheet and others one whose rules cannot be read; the app has no stylesheet without a rule. */
function hasRules({ sheet }: HTMLLinkElement): boolean {
  try {
    return sheet !== null && sheet.cssRules.length > 0
  } catch {
    return false
  }
}

/** Puts a new request for the same stylesheet in the place of one that failed, so that the order of the styles stays, and says how it ended. */
const request = (failed: HTMLLinkElement): Promise<{ link: HTMLLinkElement; hasArrived: boolean }> =>
  new Promise((resolve) => {
    const link = failed.cloneNode() as HTMLLinkElement
    link.addEventListener('load', () => resolve({ link, hasArrived: true }), { once: true })
    link.addEventListener('error', () => resolve({ link, hasArrived: false }), { once: true })
    failed.replaceWith(link)
  })

async function askAgain(missing: HTMLLinkElement): Promise<void> {
  let last = missing
  for (const milliseconds of WAITS) {
    await wait(milliseconds)
    const { link, hasArrived } = await request(last)
    if (hasArrived) return
    last = link
  }
}

/**
 * Asks again for the page's stylesheets that did not arrive, such as when a phone goes from Wi-Fi to mobile data while the app opens: the browser does not ask a second time,
 * and the app would be drawn without its styles until it is loaded again. Nothing is returned when all of them are there, so that the first draw waits for nothing; else a
 * promise that is kept once they are there, when the last request has failed too, or after three seconds. A request that still waits then stays in the page, and its
 * styles apply when it is answered.
 *
 * To be called by the page's script, which the browser runs only when every stylesheet before it has arrived or failed, and before that script loads any other page.
 */
export function stylesheetsAgain(): Promise<void> | undefined {
  const missing = [...document.head.querySelectorAll<HTMLLinkElement>('link[rel="stylesheet"]')].filter((link) => !hasRules(link))
  return missing.length === 0 ? undefined : Promise.race([Promise.all(missing.map(askAgain)).then(() => undefined), wait(LONGEST)])
}
