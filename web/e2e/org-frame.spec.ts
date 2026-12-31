import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, screenshot, stickingOut } from './helpers'

const DIRECTORY = 'e2e-screenshots'
const bar = (page: Page) => page.locator('.unit-top')
const top = async (page: Page, selector: string): Promise<number> => (await page.locator(selector).boundingBox())!.y

test('the Japanese plugin catalog introduction fits on one line at 390px', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', plugins: 'sample' })
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 390, height: 844 })
  await page.route('**/api/plugins', (route) => route.fulfill({ json: {
    plugins: [{ id: 'uptime', label: 'Uptime', reads: 'Reads response time.', isOn: true, attachedTo: [], settings: [], rules: [], outputs: [{ id: 'delay', label: 'Response time', unit: 'seconds' }] }],
  } }))
  await page.route('**/api/orgs/acme/units/*/plugins*', route => route.fulfill({ json: { org: 'acme', unit: 'app', panels: [] } }))
  await page.goto('/org/acme/app?tab=goal&lang=ja')

  const intro = page.locator('.unit-plugin-start > header')
  const description = intro.getByText('プラグインが読む数字に、目標と期限を決められます。')
  await expect(description).toBeVisible()
  await page.evaluate(() => document.fonts.ready)
  await expect(description).toHaveCSS('font-size', '13px')
  expect(await description.evaluate((node) => {
    const words = document.createRange()
    words.selectNodeContents(node)
    return new Set(Array.from(words.getClientRects(), (rect) => rect.top)).size
  })).toBe(1)
  const catalog = page.getByRole('heading', { name: 'プラグインを追加', exact: true })
  const boxes = await Promise.all([description.boundingBox(), catalog.boundingBox()])
  const [words, heading] = boxes
  if (words === null || heading === null) throw Error('the catalog is missing')
  expect(heading.y - words.y - words.height).toBe(24)
  await expect(intro).toHaveCSS('padding-top', '13px')
})

test('beside each other the list and the page scroll by themselves, and the bar of the page stays at the top of the window', async ({ page, request }) => {
  await resetNode(request, { chart: 'goals', outcomes: true, tickets: true })
  // Without it a line about the browser stands over the panes.
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 1280, height: 480 })
  await page.goto('/org/acme/app?tab=goal')
  await expect(page.getByRole('article', { name: 'Activation' })).toBeVisible()
  expect(await top(page, '.unit-top')).toBe(0)
  const detail = page.locator('.units-detail')
  const list = page.locator('.units-list')
  await detail.evaluate((node) => node.scrollTo({ top: 200 }))
  expect(await detail.evaluate((node) => node.scrollTop)).toBe(200)
  expect(await top(page, '.unit-top')).toBe(0)
  expect(await list.evaluate((node) => node.scrollTop)).toBe(0)
  expect(await page.evaluate(() => document.documentElement.scrollHeight - window.innerHeight)).toBeLessThanOrEqual(0)
  // The next page begins at its start.
  await page.getByRole('navigation', { name: 'Pages of App' }).getByRole('link', { name: 'Tasks' }).click()
  await expect.poll(() => detail.evaluate((node) => node.scrollTop)).toBe(0)
})

test('on a phone the bar stays at the top while the page scrolls under it, with the way back at its start', async ({ page, request }) => {
  await resetNode(request, { chart: 'goals', outcomes: true })
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 390, height: 640 })
  await page.goto('/org/acme/app?tab=goal')
  await expect(page.getByRole('article', { name: 'Activation' })).toBeVisible()
  await page.evaluate(() => window.scrollTo({ top: 200 }))
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(200)
  expect(await top(page, '.unit-top')).toBe(0)
  const back = bar(page).getByRole('link', { name: 'Units' })
  const box = (await back.boundingBox())!
  expect(Math.min(box.width, box.height)).toBeGreaterThanOrEqual(44)
  await back.click()
  await expect(page.getByRole('group', { name: 'Tree of units' })).toBeVisible()
  await expect(page.locator('.units-detail')).toBeHidden()
})

// Beside the page where the two have room, over its end where they have not, and over all of it on a phone.
for (const [size, viewport, isBeside] of [
  ['full', { width: 1720, height: 900 }, true],
  ['wide', { width: 1280, height: 800 }, true],
  ['narrow', { width: 1152, height: 800 }, false],
  ['phone', { width: 390, height: 844 }, false],
] as const) {
  for (const theme of ['light', 'dark'] as const) {
    test(`a task opens beside the list and Escape closes it, in ${theme} at ${size} width`, async ({ page, request }) => {
      await resetNode(request, { tickets: true, chart: 'sample', activity: true })
      await enrolBrowser(page, request)
      await page.setViewportSize(viewport)
      await page.goto(`/org/acme/app?tab=tasks&theme=${theme}`)
      const row = page.getByRole('region', { name: 'Tasks', exact: true }).getByRole('button', { name: /Ask for a passkey on the sign-in page/ })
      await row.click()
      const side = page.locator('.units-side')
      await expect(side.getByRole('heading', { level: 2, name: 'Ask for a passkey on the sign-in page' })).toBeVisible()
      // The slide has come to its end.
      await expect.poll(() => side.evaluate((node) => node.getAnimations({ subtree: true }).length)).toBe(0)
      const box = (await side.boundingBox())!
      // The phone reserves a scrollbar gutter even when there is nothing to scroll.
      const pageWidth = await page.evaluate(() => document.documentElement.getBoundingClientRect().width)
      expect(box.x + box.width).toBeCloseTo(pageWidth, 0)
      const detail = (await page.locator('.units-detail').boundingBox())!
      expect(detail.x + detail.width <= box.x + 1).toBe(isBeside)
      if (size === 'phone') {
        expect(box.x).toBeCloseTo(0, 0)
        await expect(row).toBeHidden()
      } else expect(box.width).toBe(isBeside ? 360 : 380)
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/org-frame-task-${theme}-${size}.png`, animations: 'disabled' })
      await page.keyboard.press('Escape')
      await expect(side).toBeHidden()
      await expect(row).toBeVisible()
      await expect(row).toBeFocused()
    })
  }
}

for (const [size, viewport] of [['wide', { width: 1280, height: 800 }], ['full', { width: 1440, height: 900 }], ['phone', { width: 390, height: 844 }]] as const) {
  for (const theme of ['light', 'dark'] as const) {
    test(`the plugins of a team, their settings and the question before one is taken away in ${theme} at ${size} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'goals', plugins: 'sample', unitPanels: 'sample', kpiSources: true })
      await enrolBrowser(page, request)
      await page.setViewportSize(viewport)
      await page.goto(`/org/acme/app?tab=goal&theme=${theme}`)
      const plugins = page.getByRole('region', { name: 'Plugins' })
      const uptime = plugins.getByRole('listitem', { name: 'Uptime' }).first()
      await expect(uptime.locator('.unit-plugin-broken')).toContainText('Answers within')
      await uptime.getByRole('button', { name: 'Uptime', exact: true }).click()
      await expect(uptime.getByText('Answered 200 in 2.4 s')).toBeVisible()
      await expect(uptime.getByText('Answers within', { exact: true })).toHaveCount(1)
      await page.evaluate(() => document.fonts.ready)
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(plugins, { path: `${DIRECTORY}/org-frame-plugins-${theme}-${size}.png`, animations: 'disabled' })

      const button = uptime.getByRole('button', { name: 'Settings of Uptime' })
      const box = page.getByRole('dialog', { name: 'Settings of Uptime' })
      await button.click()
      await expect(box.getByRole('textbox', { name: 'Answers within' })).toBeVisible()
      await expect(box.getByText('How often it is read', { exact: true })).toHaveCSS('font-weight', '500')
      await expect(box.locator('.unit-plugin-field label')).toHaveCSS('font-weight', '600')
      await expect(box.locator('.unit-plugin-switch label')).toHaveCSS('font-weight', '600')
      await box.getByRole('textbox', { name: 'Answers within' }).fill('3')
      await expect(box.getByRole('button', { name: 'Save' })).toBeEnabled()
      // It is whole inside the window, and under its button or over it, never on it.
      const [form, opener] = [(await box.boundingBox())!, (await button.boundingBox())!]
      expect(form.x).toBeGreaterThanOrEqual(8)
      expect(form.x + form.width).toBeLessThanOrEqual(viewport.width - 8)
      expect(form.y).toBeGreaterThanOrEqual(8)
      expect(form.y + form.height).toBeLessThanOrEqual(viewport.height - 8)
      expect(form.y >= opener.y + opener.height || form.y + form.height <= opener.y).toBe(true)
      await screenshot(page, { path: `${DIRECTORY}/org-frame-plugin-settings-${theme}-${size}.png`, animations: 'disabled' })
      await page.keyboard.press('Escape')
      await expect(box).toHaveCount(0)
      await expect(button).toBeFocused()

      await button.click()
      await box.getByRole('button', { name: 'Remove from the unit' }).click()
      const question = page.getByRole('alertdialog', { name: 'Detach Uptime from App?' })
      await expect(question.getByText(/No new numbers come in for/)).toBeVisible()
      await screenshot(page, { path: `${DIRECTORY}/org-frame-plugin-question-${theme}-${size}.png`, animations: 'disabled' })
      await question.getByRole('button', { name: 'Detach' }).click()
      await expect(question).toHaveCount(0)
    })

    test(`the page of a team in ${theme} at ${size} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'goals', outcomes: true })
      await enrolBrowser(page, request)
      await page.setViewportSize(viewport)
      await page.goto(`/org/acme/app?tab=goal&theme=${theme}`)
      await expect(page.getByRole('article', { name: 'Activation' })).toBeVisible()
      await page.evaluate(() => document.fonts.ready)
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      // One line for the name and one for the way: the bar is as high as it is drawn.
      expect((await page.locator('.unit-head').boundingBox())!.height).toBeLessThanOrEqual(64)
      await screenshot(page, { path: `${DIRECTORY}/org-frame-team-${theme}-${size}.png`, animations: 'disabled' })
    })

    test(`the course of a number with its target in ${theme} at ${size} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'goals', outcomes: true })
      await enrolBrowser(page, request)
      await page.setViewportSize(viewport)
      await page.goto(`/org/acme/product?tab=goal&theme=${theme}`)
      const activation = page.getByRole('article', { name: 'Activation' })
      await expect(activation.getByText('Target 50%', { exact: true })).toBeVisible()
      await page.evaluate(() => document.fonts.ready)
      const course = activation.getByRole('group', { name: 'Activation, over the period' })
      // Every tick is beside the plot and inside the card.
      const card = (await activation.boundingBox())!
      for (const tick of await activation.locator('.kpi-trend-ticks span').all()) expect((await tick.boundingBox())!.x).toBeGreaterThanOrEqual(card.x)
      const box = (await course.boundingBox())!
      await course.hover({ position: { x: box.width - 4, y: box.height / 2 } })
      await expect(activation.locator('.kpi-trend-tip')).toHaveText('43.2%Nov 24')
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(activation, { path: `${DIRECTORY}/org-frame-course-${theme}-${size}.png`, animations: 'disabled' })
    })

    test(`the page of a seat in ${theme} at ${size} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample' })
      await enrolBrowser(page, request)
      await page.setViewportSize(viewport)
      await page.goto(`/org/acme/app?seat=frank&theme=${theme}`)
      await expect(bar(page)).toBeVisible()
      const face = bar(page).locator('.unit-head > .seat-circle')
      await expect(face).toHaveCSS('border-top-style', 'dashed')
      await expect(face).toHaveCSS('width', '36px')
      await expect(face.locator('.icon')).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/org-frame-seat-${theme}-${size}.png`, animations: 'disabled' })
    })
  }
}
