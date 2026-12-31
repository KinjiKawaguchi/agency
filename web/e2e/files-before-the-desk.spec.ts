import { expect, test, type Page } from '@playwright/test'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { resetNode } from './helpers'

/** How many files and answers the first request of the desk needs before it is drawn: each one costs the browser a turn of its own, however small it is (web/vite/sharedParts.ts). */
const MOST_NEEDED_BY_THE_DESK = 28

/** What the node says that the first request is drawn from: the viewer, what the node can do, the decisions taken, and each team. */
const ANSWERS = [/^\/api\/me$/, /^\/api\/about$/, /^\/api\/decisions$/, /^\/api\/orgs\/[^/]+\/teams\/[^/]+\/view$/]

/** A file the inbox fetches ahead, once the browser is idle, for the request that is opened next. */
const FETCHED_FOR_LATER = /^\/assets\/openRequest-/

/**
 * The scripts and styles the inbox opens with, as the build wrote them down: those `index.html` names, and those the first script asks for in one go when it fetches the inbox. What the inbox
 * fetches apart from these, such as the page of an opened request, is not among them.
 */
function filesOfTheDesk(): ReadonlySet<string> {
  const dist = join(import.meta.dirname, '..', 'dist')
  const initial = [...readFileSync(join(dist, 'index.html'), 'utf8').matchAll(/(?:src|href)="(\/assets\/[^"]+\.(?:js|css))"/g)].map((found) => found[1] ?? '')
  const first = initial.find((path) => path.endsWith('.js')) ?? ''
  const script = readFileSync(join(dist, first), 'utf8')
  const all = /__vite__mapDeps=.*?=(\["assets\/[^\]]*\])/.exec(script)?.[1]
  const ofTheInbox = /import\([`'"]\.\/DeskPage-[\w-]+\.js[`'"]\)(?:(?!import\().)*?__vite__mapDeps\((\[[\d,]+\])\)/.exec(script)?.[1]
  if (all === undefined || ofTheInbox === undefined) throw new Error('The build no longer writes down which files the inbox opens with the way this test reads it.')
  const names = JSON.parse(all) as string[]
  return new Set([...initial, ...(JSON.parse(ofTheInbox) as number[]).map((at) => `/${names[at]}`)])
}

/**
 * Opens the desk with every other file and answer held back for good, and gives what was asked for of its own once the first request is drawn. That it is drawn shows that it needs nothing of
 * what is held back, so the count does not depend on how much the page asks for ahead of what comes later, or on how late the request is drawn. `isLate` keeps the teams' answers until the page
 * has asked for what it fetches ahead, as on a machine that is busy.
 */
async function neededBeforeTheDesk(page: Page, isLate: boolean): Promise<string[]> {
  const files = filesOfTheDesk()
  const needed = new Set<string>()
  const heldBack = new Set<string>()
  let laterIsAsked = (): void => undefined
  const askedForLater = new Promise<void>((resolve) => (laterIsAsked = resolve))
  await page.route(/\/(assets|api)\//, async (route) => {
    const path = new URL(route.request().url()).pathname
    if (!files.has(path) && !ANSWERS.some((one) => one.test(path))) {
      heldBack.add(path)
      if (FETCHED_FOR_LATER.test(path)) laterIsAsked()
      return
    }
    needed.add(path)
    if (isLate && path.endsWith('/view')) await askedForLater
    await route.continue()
  })
  await page.goto('/desk', { waitUntil: 'commit' })
  await page
    .getByRole('option')
    .first()
    .waitFor({ timeout: 20_000 })
    .catch(() => {
      throw new Error(`The first request is not drawn without one of these, which the inbox does not open with:\n${[...heldBack].join('\n')}`)
    })
  return [...needed]
}

// A service worker would answer in the node's place.
test.use({ serviceWorkers: 'block' })

for (const [when, isLate] of [['at once', false], ['late, after the page has asked for what comes next', true]] as const) {
  test(`needs few files before it draws the first request of the desk ${when}`, async ({ page, request }) => {
    await resetNode(request)
    const needed = await neededBeforeTheDesk(page, isLate)
    expect(needed.filter((path) => path.endsWith('.js')).length, 'the scripts were recorded').toBeGreaterThan(1)
    expect(needed.length, needed.join('\n')).toBeLessThanOrEqual(MOST_NEEDED_BY_THE_DESK)
  })
}
