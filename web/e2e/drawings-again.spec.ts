import { expect, test, type Page } from '@playwright/test'
import { FRAME_ICONS, ICON_NAMES, STATE_KINDS } from '../src/icons/names'
import { resetNode } from './helpers'
import { withStandInRecognition } from './standInRecognition'

// The service worker would answer for the file it keeps; here the network is what answers.
test.use({ serviceWorkers: 'block' })

const DRAWINGS = /\/assets\/pageDrawings-[^/]+\.js$/
const ALL = ICON_NAMES.length + STATE_KINDS.length

/** Drops the page's first `times` requests for the drawings of the pages' icons, as a network that changes does, and counts them all. */
async function drop(page: Page, times: number): Promise<() => number> {
  let asked = 0
  await page.route(DRAWINGS, (route) => {
    asked += 1
    return asked <= times ? route.abort('connectionreset') : route.continue()
  })
  return () => asked
}

test('has its icons, with nothing pressed, when the file of their drawings did not arrive the first time', async ({ page, request }) => {
  await resetNode(request)
  // The settings' first page asks the browser's speech recognition, which ends a headless Chromium's page.
  await withStandInRecognition(page)
  const asked = await drop(page, 1)
  await page.goto('/settings')
  await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible()
  await expect(page.locator('svg.icon-sprite symbol')).toHaveCount(ALL)
  expect(asked()).toBe(2)
})

test('draws the page when the file of the drawings never arrives, and a button with no picture has its name and does its work', async ({ page, request }) => {
  await resetNode(request, { conversations: true })
  // The talk window stands open, as it was left.
  await page.addInitScript(() => window.localStorage.setItem('agency.talk.window.alice', JSON.stringify({ layout: 'floating', presence: 'open', place: { org: 'acme', team: 'app', talkWith: 'lead' }, position: null })))
  const asked = await drop(page, Number.POSITIVE_INFINITY)
  await page.goto('/desk')
  const talk = page.locator('.tw-window')
  await expect(talk).toBeVisible()
  await expect.poll(asked).toBeGreaterThanOrEqual(2)
  await expect(page.getByText('This page could not be loaded.')).toHaveCount(0)
  // Only the frame's drawings are here, so the window's way to close it is a button with an empty box.
  await expect(page.locator('svg.icon-sprite symbol')).toHaveCount(FRAME_ICONS.length)
  const nameless = await page.evaluate(() =>
    Array.from(document.querySelectorAll('button, a[href]'))
      .filter((control) => control.querySelector('svg.icon') !== null && control.textContent?.trim() === '' && !control.getAttribute('aria-label'))
      .map((control) => control.outerHTML),
  )
  expect(nameless).toEqual([])
  await talk.getByRole('button', { name: 'Close' }).click()
  await expect(page.locator('.tw-pill')).toBeVisible()
})
