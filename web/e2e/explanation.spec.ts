import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { pageScrollsSideways, resetNode, screenshot } from './helpers'

// A request that carries an explanation is drawn as the author wrote it: the summary, the background and the parts, in the first post of the open request, with the web
// addresses of its free texts as links (agency#2307). CI keeps a screenshot of each width in both themes, so that a reviewer sees how the parts and their links lay out on a
// phone, a wide screen and a very wide one.
const DIRECTORY = 'e2e-screenshots'
const WIDTHS = [
  { name: 'phone', width: 390, height: 844 },
  { name: 'wide', width: 1000, height: 900 },
  { name: 'very-wide', width: 1500, height: 1000 },
] as const

const PROPOSAL_ID = 'r-20261124-113000-c3d4'

test.beforeAll(() => mkdirSync(DIRECTORY, { recursive: true }))

/** A part the author wrote with an address that is a link, two that are not, and a Markdown link, which is not read and stays as written. */
const LINKS_PART = {
  type: 'text',
  title: 'Where to read more',
  text: 'The pull request is https://example.com/acme/app/pull/12. Not links: javascript:alert(1) and file:///etc/hosts. Written as Markdown: [the report](https://report.example/q4).',
}

/** The team's view with `LINKS_PART` first in the proposal's explanation. */
async function withLinks(page: Page): Promise<void> {
  await page.route('**/api/orgs/*/teams/*/view', async (route) => {
    const response = await route.fetch()
    const add = (inside: unknown): unknown => {
      if (Array.isArray(inside)) return inside.map(add)
      if (typeof inside !== 'object' || inside === null) return inside
      const object = Object.fromEntries(Object.entries(inside).map(([key, one]) => [key, add(one)]))
      const explanation = object['explanation'] as { parts: unknown[] } | undefined
      return object['id'] === PROPOSAL_ID && explanation !== undefined ? { ...object, explanation: { ...explanation, parts: [LINKS_PART, ...explanation.parts] } } : object
    }
    await route.fulfill({ response, json: add(await response.json()) })
  })
}

for (const width of WIDTHS) {
  for (const theme of ['light', 'dark'] as const) {
    test(`the explanation of a request in ${theme} at ${width.name} width`, async ({ page, request }) => {
      await resetNode(request, { richRequests: true })
      await withLinks(page)
      await page.setViewportSize({ width: width.width, height: width.height })
      await page.goto(`/desk?theme=${theme}&item=acme:app:${PROPOSAL_ID}`)
      const body = page.locator('.inbox-post.is-first .inbox-explanation')
      await expect(body).toBeVisible()
      await expect(body.getByText('Decide whether a second frontend agent works on the web client for two weeks.')).toBeVisible()
      await expect(body.getByRole('table')).toBeVisible()
      // The layout holds, and the author's addresses that may be opened are the only links: the https one and the address the Markdown link names.
      expect(await pageScrollsSideways(page)).toBe(false)
      await expect(body.locator('a')).toHaveText(['https://example.com/acme/app/pull/12', 'https://report.example/q4'])
      await expect(body.getByText(/javascript:alert\(1\) and file:\/\/\/etc\/hosts/)).toBeVisible()
      await body.scrollIntoViewIfNeeded()
      await screenshot(page, { path: `${DIRECTORY}/explanation-${theme}-${width.name}.png`, fullPage: true, animations: 'disabled' })
    })
  }
}

test('a link of the explanation opens its address in a new tab, which cannot reach the page', async ({ page, request, context }) => {
  await resetNode(request, { richRequests: true })
  await withLinks(page)
  await context.route('https://example.com/**', (route) => route.fulfill({ contentType: 'text/html', body: '<p>The pull request</p>' }))
  await page.goto(`/desk?item=acme:app:${PROPOSAL_ID}`)
  const link = page.locator('.inbox-post.is-first .inbox-explanation a', { hasText: 'https://example.com/acme/app/pull/12' })
  const [opened] = await Promise.all([context.waitForEvent('page'), link.click()])
  await opened.waitForLoadState()
  expect(opened.url()).toBe('https://example.com/acme/app/pull/12')
  expect(await opened.evaluate(() => window.opener)).toBeNull()
  // The page of the request stays where it was.
  await expect(page.locator('.inbox-post.is-first .inbox-explanation')).toBeVisible()
})
