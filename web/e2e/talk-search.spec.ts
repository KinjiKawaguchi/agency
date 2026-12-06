import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, screenshot, stickingOut, trackErrors } from './helpers'

// The talk list's search and its counts in a real browser: the words in the body and never in the address, the states of the search, and the rows with and without a count.

const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'wide', width: 1280, height: 800 },
  { name: '390', width: 390, height: 800 },
] as const

let errors: () => string[]
test.beforeEach(({ page }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  errors = trackErrors(page)
})
test.afterEach(() => {
  // The failing search is the node's refusal on purpose: the browser says so in its console.
  expect(errors().filter((line) => !/status of 500|Failed to load resource/i.test(line))).toEqual([])
})

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`shows the rows with a count and without, then searching, the answer and a failed search, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample', conversations: true, conversationSearch: true, conversationUnread: true, unreadCounts: { lead: 2, 'swe-1': 1 } })
      const addresses: string[] = []
      page.on('request', (one) => addresses.push(one.url()))
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/talk?theme=${theme}`)
      await expect(page.getByRole('list', { name: 'Agents' })).toBeVisible()
      await expect(page.getByText('2 new replies')).toBeAttached()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/talk-search-rows-${theme}-${viewport.name}.png`, animations: 'disabled' })

      await page.getByRole('button', { name: 'Search' }).click()
      const field = page.getByRole('searchbox')
      await expect(field).toHaveAttribute('placeholder', 'Names, teams and messages')
      let release: () => void = () => undefined
      const gate = new Promise<void>((resolve) => {
        release = resolve
      })
      await page.route('**/api/conversations/search', async (route) => {
        await gate
        await route.fallback()
      })
      await field.fill('sign-in')
      await expect(page.getByText('Searching…')).toBeVisible()
      await screenshot(page, { path: `${DIRECTORY}/talk-search-searching-${theme}-${viewport.name}.png`, animations: 'disabled' })
      release()
      await expect(page.getByRole('list', { name: 'Agents' }).getByRole('listitem')).toHaveCount(1)
      await expect(page.locator('.talk-hit')).toContainText('The sign-in page is in review')
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/talk-search-result-${theme}-${viewport.name}.png`, animations: 'disabled' })
      // The words are in the body of the call: no address of any request holds them.
      expect(addresses.filter((url) => url.includes('sign-in') || url.includes('sign%2Din'))).toEqual([])
      expect(page.url()).not.toContain('sign')

      await page.unroute('**/api/conversations/search')
      await page.route('**/api/conversations/search', (route) => route.fulfill({ status: 500, json: { error: 'The index is being rebuilt.' } }))
      await field.fill('review')
      // Why, in the app's words, and that the rows below are from before; the words typed are not in it.
      await expect(page.getByRole('alert')).toContainText('The search could not be run: The node could not answer just now. Try again in a moment. Below is the list from before the search.')
      await expect(page.getByRole('alert')).not.toContainText('review')
      await expect(page.getByRole('alert').getByRole('button', { name: 'Read again' })).toBeVisible()
      await screenshot(page, { path: `${DIRECTORY}/talk-search-failed-${theme}-${viewport.name}.png`, animations: 'disabled' })
    })
  }
}

test('does not move the rows when the search says it is searching, and when it has answered', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true, conversationSearch: true })
  await page.setViewportSize({ width: 390, height: 800 })
  await page.route('**/api/conversations/search', async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 700))
    await route.fallback()
  })
  await page.goto('/talk')
  await page.getByRole('button', { name: 'Search' }).click()
  await page.getByRole('searchbox').fill('a')
  const top = async (): Promise<number> => (await page.getByRole('list', { name: 'Agents' }).boundingBox())?.y ?? -1
  await expect(page.getByRole('status').filter({ hasText: 'Searching…' })).toBeVisible()
  const whileSearching = await top()
  await expect(page.getByRole('status').filter({ hasText: 'Searching…' })).toBeHidden()
  expect(await top()).toBe(whileSearching)
})
