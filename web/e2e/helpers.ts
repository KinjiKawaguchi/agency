import { expect, test, type APIRequestContext, type Locator, type Page, type Request } from '@playwright/test'
import { queryOfFeatures, type AskedOfFeatures } from '../src/mock/features/index'
import { keepsScreenshots } from '../src/test/screenshotSwitch'

/** What a test may ask of the mock node: the features of the Client API (`src/mock/features`, each states how it is asked for), and the rest. */
export interface NodeOptions extends AskedOfFeatures {
  /** Make the `site` team a stale copy that could not be refreshed. */
  siteError?: string
  /** What the node reports for an accepted decision. */
  outcome?: 'queued' | 'delivered'
  /** Nothing waits on anyone, and nothing was decided before. */
  empty?: boolean
  /** The owner reads the node's own measurements (`usual`, `empty`, or `slow`); `absent` is a node that does not measure. */
  metrics?: 'usual' | 'empty' | 'slow' | 'clients' | 'absent'
  /** The node has made a claim link for one seat with this code; `claimFails` is how a claim of it ends, when it does not. */
  claim?: { code: string; fails?: 'unknown' | 'expired' | 'other-email' | 'taken' }
  /** The node's configuration names two other home nodes, Work and a Lab on this machine. */
  homeNodes?: boolean
  /** The org's recovery was started and waits, as the node says it. */
  recovery?: boolean
  /** What the node says of the recovery key of its orgs: that there is none, or nothing (`absent`). Otherwise each has one. */
  recoveryKey?: 'none' | 'absent'
  /** Two changes wait for the root key's signature, as the node tells its owner. */
  rootChanges?: boolean
  /** The root's node takes approvals from the owner's devices, and holds a target taken off a unit and a device added. */
  rootApprovals?: boolean
  /** The root key's node holds a device change for its owner to sign: the approval answers `pending`. */
  pendingRoot?: boolean
  /** A request is addressed to a seat the viewer answers for: the desk says whom it is for. */
  relayedFor?: boolean
  /** Adds the orgs Lab and Club: a stuck team, a stale copy, a large team, and one that cannot be read. */
  moreOrgs?: boolean
  /** The account has a second device, Work laptop, which can be removed. */
  laptop?: boolean
  /** The viewer is this member of the org, hosted by the node as a guest (an id such as `carol`). */
  guest?: string
}

/** Starts the mock node over, with its sample data and the given options. */
export async function resetNode(request: APIRequestContext, options: NodeOptions = {}): Promise<void> {
  const query = new URLSearchParams()
  for (const [key, value] of queryOfFeatures(options)) query.set(key, value)
  if (options.siteError !== undefined) query.set('siteError', options.siteError)
  if (options.outcome !== undefined) query.set('outcome', options.outcome)
  if (options.empty === true) query.set('empty', '1')
  if (options.moreOrgs === true) query.set('orgs', 'more')
  if (options.metrics !== undefined) query.set('metrics', options.metrics)
  if (options.homeNodes === true) query.set('homeNodes', '1')
  if (options.recovery === true) query.set('recovery', '1')
  if (options.recoveryKey !== undefined) query.set('recoveryKey', options.recoveryKey)
  if (options.rootChanges === true) query.set('rootChanges', '1')
  if (options.rootApprovals === true) query.set('rootApprovals', '1')
  if (options.pendingRoot === true) query.set('pendingRoot', '1')
  if (options.relayedFor === true) query.set('relayedFor', '1')
  if (options.guest !== undefined) query.set('guest', options.guest)
  if (options.laptop === true) query.set('laptop', '1')
  if (options.claim !== undefined) {
    query.set('claim', options.claim.code)
    if (options.claim.fails !== undefined) query.set('claimFails', options.claim.fails)
  }
  const reply = await request.post(`/__mock/reset?${query.toString()}`)
  expect(reply.status()).toBe(204)
}

/** Shows a request of the inbox: where the list and the open request are side by side one is open already, and on a phone the first card is opened. */
export async function showFirstRequest(page: Page): Promise<void> {
  const article = page.getByRole('article')
  await expect(page.locator('.inbox').getByRole('option').first()).toBeVisible()
  if (!(await article.isVisible())) await page.locator('.inbox').getByRole('option').first().click()
  await expect(article).toBeVisible()
  await settled(page)
}

/** Opens the menu to decide from the head of the open request, and gives the box in it. */
export async function openDecide(page: Page): Promise<Locator> {
  const button = page.locator('.inbox-decide > button')
  await expect(button).toBeVisible()
  if ((await button.getAttribute('aria-expanded')) === 'false') await button.click()
  const box = page.locator('.inbox-decide-menu .inbox-box')
  await expect(box).toBeVisible()
  return box
}

/** Opens the comments from the head of the open request. */
export async function openComments(page: Page): Promise<Locator> {
  const button = page.locator('.request-comments > button')
  await expect(button).toBeVisible()
  if ((await button.getAttribute('aria-pressed')) === 'false') await button.click()
  const drawer = page.getByRole('complementary', { name: 'Comments' })
  await expect(drawer).toBeVisible()
  return drawer
}

/** The group of what was handled in the inbox, unfolded: as given it is only its name and its count. */
export async function openHandled(page: Page, name = 'Handled'): Promise<Locator> {
  const group = page.getByRole('region', { name })
  const head = group.locator('.inbox-group-head button')
  await expect(head).toBeVisible()
  // Looked at and pressed in one step of the page: the group unfolds by itself once a decision waits to be sent again, and a press that comes just after that would fold it.
  await head.evaluate((button: HTMLElement) => {
    if (button.getAttribute('aria-expanded') === 'false') button.click()
  })
  await expect(head).toHaveAttribute('aria-expanded', 'true')
  return group
}

/** What Chromium logs when the connection for the service worker's script is cut. It says no file and no reason. */
const WORKER_LOST = 'An unknown error occurred when fetching the script.'

/** Collects what the page logs as errors, so a test can fail on a broken page that still looks right. */
export function trackErrors(page: Page): () => string[] {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('console', (message) => {
    // A refused request is logged by the browser; the tests that expect one check the screen instead.
    if (message.type() === 'error' && !message.text().includes('Failed to load resource')) errors.push(message.text())
  })
  // A built file of the app that never came leaves the page without its styles or a part of it, and what the test then sees says nothing of the cause.
  const missing = new Map<string, string>()
  const builtFile = (request: Request): string | undefined => {
    const { pathname } = new URL(request.url())
    return pathname.startsWith('/assets/') ? pathname : undefined
  }
  page.on('requestfailed', (request) => {
    const file = builtFile(request)
    const reason = request.failure()?.errorText
    // The browser itself ends what a page that is left was still loading: Chromium by the first name, Firefox by the second.
    if (file !== undefined && reason !== 'net::ERR_ABORTED' && reason !== 'NS_BINDING_ABORTED') missing.set(file, `${file} did not arrive: ${reason}`)
  })
  page.on('response', (response) => {
    const file = builtFile(response.request())
    if (file === undefined) return
    if (response.status() >= 400) missing.set(file, `${file} did not arrive: ${response.status()}`)
    else missing.delete(file)
  })
  // The worker's script is asked for by the browser and not by the page, so its failure is told to the context alone. It only gives the line above its file and reason.
  let workerLost = ''
  page.context().on('requestfailed', (request) => {
    if (new URL(request.url()).pathname === '/sw.js') workerLost = ` /sw.js did not arrive: ${request.failure()?.errorText}`
  })
  return () => [...errors.map((error) => (error === WORKER_LOST ? error + workerLost : error)), ...missing.values()]
}

/** What two measures of the same size may differ by: a browser gives them as fractions, and not always to the last digit. */
export const HAIR = 0.05

/** True when the page itself scrolls sideways. A chart may scroll inside its own frame, but the page may not. */
export const pageScrollsSideways = (page: Page): Promise<boolean> =>
  page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth)

/**
 * Adds this browser as a device, the way the owner does the first time: it asks the node, and the node's
 * terminal confirms the code (`agency device-add`, stood in for by the mock). Decisions need it, since
 * the node takes only decisions signed by a device. `origin` is for a page that is not under the base
 * URL: a browser keeps its key per origin.
 */
export async function enrolBrowser(page: Page, request: APIRequestContext, origin = ''): Promise<string> {
  // The confirmation before deciding is left off, so that the button that decides is what sends; the specs of the confirmation turn it on.
  await page.addInitScript(() => {
    if (window.localStorage.getItem('agency.inbox.confirmBefore') === null) window.localStorage.setItem('agency.inbox.confirmBefore', 'off')
  })
  await page.goto(`${origin}/devices`)
  await page.getByRole('button', { name: 'Request registration' }).click()
  await expect(page.getByText(/Waiting for you to approve this device/)).toBeVisible()
  const code = (await page.getByLabel('Pairing code of this device').textContent()) ?? ''
  expect((await request.post(`/__mock/device-add?code=${code}`)).status()).toBe(204)
  await page.reload()
  await expect(page.getByText('this device', { exact: true })).toBeVisible()
  return code
}

/**
 * Elements that stick out past the edge of the screen without a scrolling box of their own around them, once the layout has settled.
 * `scrollWidth` alone can pass on a phone, where a browser widens its layout to fit wide content and then
 * shows the page zoomed out and swaying sideways, so the boxes are measured too.
 *
 * The page is measured again, a frame later, until two readings are the same: a measure taken in the frame a text was changed, or while a font or a style is
 * still arriving, is a reading of a layout that is not the one a person sees (#2199). A box that sticks out for good gives the same reading twice and is returned.
 */
export const stickingOut = (page: Page): Promise<string[]> =>
  page.evaluate(async () => {
    const edge = document.documentElement.clientWidth
    const clipped = (element: Element): boolean => {
      for (let up = element.parentElement; up !== null && up !== document.body; up = up.parentElement) {
        if (getComputedStyle(up).overflowX !== 'visible') return true
      }
      return false
    }
    const measure = (): string[] => {
      const found: string[] = []
      for (const element of Array.from(document.body.querySelectorAll('*'))) {
        const style = getComputedStyle(element)
        if (style.display === 'none' || style.position === 'fixed' || clipped(element)) continue
        const box = element.getBoundingClientRect()
        if (box.width === 0 || box.height === 0) continue
        if (box.right > edge + 0.5 || box.left < -0.5) {
          const text = (element.textContent ?? '').trim().slice(0, 30)
          found.push(`${element.tagName.toLowerCase()}.${String(element.getAttribute('class') ?? '').split(' ')[0]} "${text}" ${Math.round(box.left)}..${Math.round(box.right)} of ${edge}`)
        }
      }
      return found
    }
    const nextFrame = (): Promise<void> => new Promise((resolve) => requestAnimationFrame(() => resolve()))
    await document.fonts.ready
    await nextFrame()
    let last = measure()
    for (let frames = 0; frames < 30; frames += 1) {
      await nextFrame()
      const now = measure()
      if (JSON.stringify(now) === JSON.stringify(last)) return now
      last = now
    }
    return last
  })

/**
 * Moves the page's clock on in steps, with the real network answering in between, until `done` holds. A read that
 * is tried again waits on a timer of the page, so a test that installed the fake clock (`page.clock.install()`)
 * needs this to get past the backoff without waiting for it.
 */
export async function waitOnClock(page: Page, done: () => Promise<boolean>): Promise<void> {
  await expect
    .poll(
      async () => {
        await page.clock.runFor(5_000)
        return done()
      },
      { timeout: 30_000, intervals: [100] },
    )
    .toBe(true)
}

/** How many envelopes the mock node has taken: its own record, which does not depend on what the page has drawn yet. */
export async function acceptedEnvelopes(request: APIRequestContext): Promise<number> {
  return ((await (await request.get('/__mock/envelopes')).json()) as unknown[]).length
}

/** Waits for a decision to have been sent and taken: first the mock node's own record of it (never a guess at how long a loaded runner takes), then the browser's keeping of it, which ends after that. */
export async function decisionsTaken(page: Page, request: APIRequestContext, count = 1): Promise<void> {
  // The test's own time is lengthened by what this waits for, so that this wait's message is the one that fails, not the test's clock.
  test.info().setTimeout(test.info().timeout + 60_000)
  await expect.poll(() => acceptedEnvelopes(request), { timeout: 30_000 }).toBe(count)
  await expect.poll(() => page.evaluate(() => (JSON.parse(window.localStorage.getItem('agency.outbox') ?? '[]') as unknown[]).length), { timeout: 30_000 }).toBe(0)
}

/**
 * Takes a screenshot for people to look at, unless the run leaves them out (`E2E_SCREENSHOTS=0`, `src/test/screenshotSwitch.ts`). Every screenshot of the
 * tests goes through here, and what a test asserts is its own lines, not this one.
 */
export async function screenshot(target: Page, options: Parameters<Page['screenshot']>[0]): Promise<void>
export async function screenshot(target: Locator, options: Parameters<Locator['screenshot']>[0]): Promise<void>
export async function screenshot(target: Page | Locator, options: Parameters<Page['screenshot']>[0]): Promise<void> {
  if (keepsScreenshots(process.env)) await target.screenshot(options)
}

/** Opens the ⓘ named `label`, checks that `said` can then be read, and closes it again. */
export async function behindInfo(page: Page, label: string, said: Locator): Promise<void> {
  await expect(said).toBeHidden()
  await page.getByRole('button', { name: label, exact: true }).click()
  await expect(said).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(said).toBeHidden()
}

/** A link to the sample's proposal: the desk opens no request by itself. */
export const PROPOSAL_AT = '/desk?item=acme:app:r-20261124-113000-c3d4'

/** Gives every request a text longer than the screen. */
export async function withLongText(page: Page): Promise<void> {
  await page.route('**/api/orgs/*/teams/*/view', async (route) => {
    const response = await route.fetch()
    const body = (await response.json()) as { view: { requests: object[] } }
    const context = Array.from({ length: 24 }, (_, index) => `Paragraph ${index + 1} of what the author wrote, long enough to run to the right edge of the screen and under whatever stands there.`).join('\n\n')
    const requests = body.view.requests.map((request) => ({ ...request, context }))
    await route.fulfill({ response, json: { ...body, view: { ...body.view, requests } } })
  })
}

/** Waits until what opening a request set in motion on the desk has come to rest, so that a position measured after it holds. */
export async function settled(page: Page): Promise<void> {
  await page.locator('.desk').evaluate(async (desk) => {
    // Opening a request can remove a notice that was animating. Its cancelled animation no longer moves the desk.
    for (;;) {
      const animations = desk.getAnimations({ subtree: true }).filter((one) =>
        one.effect?.getComputedTiming().iterations !== Infinity && (one.pending || one.playState === 'running'),
      )
      if (animations.length === 0) return
      await Promise.all(animations.map((one) => one.finished.catch((error: unknown) => {
        if (!(error instanceof DOMException) || error.name !== 'AbortError') throw error
      })))
    }
  })
}
