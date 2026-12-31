import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, screenshot, openDecide } from './helpers'

// An explanation that the runtime replaces while the owner has the request open is shown before they decide: a plain note above the box asks them to read it again, and what sends waits.
// CI keeps a screenshot of each width in both themes.
const DIRECTORY = 'e2e-screenshots'
const PROPOSAL_ID = 'r-20261124-113000-c3d4'
const WIDTHS = [
  { name: 'phone', width: 390, height: 844 },
  { name: 'wide', width: 1000, height: 900 },
  { name: 'very-wide', width: 1500, height: 1000 },
] as const

test.beforeAll(() => mkdirSync(DIRECTORY, { recursive: true }))

/** The view of a team with the proposal's summary replaced, from the moment `isReplaced` says so. */
const replacing = (isReplaced: () => boolean) => (value: unknown): unknown => {
  const walk = (inside: unknown): unknown => {
    if (Array.isArray(inside)) return inside.map(walk)
    if (typeof inside !== 'object' || inside === null) return inside
    const object = inside as Record<string, unknown>
    const next = Object.fromEntries(Object.entries(object).map(([key, one]) => [key, walk(one)]))
    return isReplaced() && object['id'] === PROPOSAL_ID && typeof object['explanation'] === 'object' ? { ...next, explanation: { ...(object['explanation'] as object), summary: 'The second agent now starts only after the release.' } } : next
  }
  return walk(value)
}

for (const width of WIDTHS) {
  for (const theme of ['light', 'dark'] as const) {
    test(`a replaced explanation holds deciding until it is read, in ${theme} at ${width.name} width`, async ({ page, request }) => {
      await resetNode(request, { richRequests: true })
      // The browser is added, so that the buttons that decide are offered (and held, not absent).
      await enrolBrowser(page, request)
      let isReplaced = false
      const replace = replacing(() => isReplaced)
      await page.route('**/api/orgs/*/teams/*/view', async (route) => {
        const response = await route.fetch()
        await route.fulfill({ response, json: replace(await response.json()) })
      })
      await page.setViewportSize({ width: width.width, height: width.height })
      // The page reads the team every 30 seconds; the clock is moved on instead of waited for.
      await page.clock.install()
      await page.goto(`/desk?theme=${theme}&item=acme:app:${PROPOSAL_ID}`)
      await expect(page.locator('.inbox-explanation')).toBeVisible()
      await (await openDecide(page)).getByRole('checkbox', { name: /Approve/ }).check({ force: true })
      const decide = page.getByRole('button', { name: 'Decide with “Approve”' })
      await expect(decide).toBeEnabled()
      // The runtime replaces the explanation; the page reads the team again at its next poll.
      isReplaced = true
      await page.clock.fastForward(31_000)
      const note = page.getByText('The contents differ from what you read. Read them again to be able to decide.')
      await expect(note).toBeVisible()
      await expect(page.getByRole('status').filter({ has: note })).toHaveAttribute('data-plain', 'true')
      await expect(page.getByText('The second agent now starts only after the release.')).toBeVisible()
      // The menu closed under the owner; opened again, it sends nothing until the explanation is read.
      await openDecide(page)
      await expect(decide).toBeDisabled()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/explanation-held-${theme}-${width.name}.png`, fullPage: true, animations: 'disabled' })
      await page.keyboard.press('Escape')
      await page.getByRole('button', { name: 'I have read it' }).click()
      await expect(note).toHaveCount(0)
      await openDecide(page)
      await expect(decide).toBeEnabled()
    })
  }
}
