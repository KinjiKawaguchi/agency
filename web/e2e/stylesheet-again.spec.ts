import { expect, test, type Page } from '@playwright/test'
import { resetNode, trackErrors } from './helpers'

// The service worker would answer for the file it keeps; here the network is what answers.
test.use({ serviceWorkers: 'block' })

const STYLESHEET = /\/assets\/index-[^/]+\.css$/

/** Drops the page's first `times` requests for its own stylesheet, as a network that changes does, and counts them all. */
async function drop(page: Page, times: number): Promise<() => number> {
  let asked = 0
  await page.route(STYLESHEET, (route) => {
    asked += 1
    return asked <= times ? route.abort('internetdisconnected') : route.continue()
  })
  return () => asked
}
const boxSizing = (page: Page): Promise<string> => page.getByRole('link', { name: 'Settings' }).evaluate((entry) => getComputedStyle(entry).boxSizing)

test('draws the app with its styles when the stylesheet did not arrive the first time', async ({ page, request }) => {
  await resetNode(request)
  const errors = trackErrors(page)
  const asked = await drop(page, 1)
  await page.goto('/settings?item=node')
  await expect(page.getByRole('link', { name: 'Settings' })).toBeVisible()
  expect(await boxSizing(page)).toBe('border-box')
  expect(asked()).toBe(2)
  // It arrived in the end, so there is nothing to report.
  expect(errors()).toEqual([])
})

test('draws the app all the same when the stylesheet never arrives, and a test that meets this names the file', async ({ page, request }) => {
  await resetNode(request)
  const errors = trackErrors(page)
  const asked = await drop(page, Number.POSITIVE_INFINITY)
  await page.goto('/settings?item=node')
  await expect(page.getByRole('link', { name: 'Settings' })).toBeVisible()
  expect(asked()).toBe(4)
  expect(errors()).toEqual([expect.stringMatching(/^\/assets\/index-[^/]+\.css did not arrive: net::ERR_INTERNET_DISCONNECTED$/)])
})

test('draws the app when the second request is never answered, and applies the styles when it is', async ({ page, request }) => {
  await resetNode(request)
  let answer = (): void => undefined
  const isAnswered = new Promise<void>((resolve) => {
    answer = resolve
  })
  let asked = 0
  await page.route(STYLESHEET, async (route) => {
    asked += 1
    if (asked === 1) return route.abort('internetdisconnected')
    await isAnswered
    return route.continue()
  })
  // The page's own load ends only with the stylesheet, so it is not waited for.
  await page.goto('/settings?item=node', { waitUntil: 'commit' })
  await expect(page.getByRole('link', { name: 'Settings' })).toBeVisible()
  expect(await boxSizing(page)).toBe('content-box')
  answer()
  await expect.poll(() => boxSizing(page)).toBe('border-box')
  expect(asked).toBe(2)
})

test('names a built file that the node answered with an error', async ({ page, request }) => {
  await resetNode(request)
  const errors = trackErrors(page)
  await page.route(STYLESHEET, (route) => route.fulfill({ status: 404, body: 'not here' }))
  await page.goto('/settings?item=node')
  await expect(page.getByRole('link', { name: 'Settings' })).toBeVisible()
  expect(errors()).toEqual([expect.stringMatching(/^\/assets\/index-[^/]+\.css did not arrive: 404$/)])
})
