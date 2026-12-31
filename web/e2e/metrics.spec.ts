import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { resetNode, screenshot } from './helpers'
import { withStandInRecognition } from './standInRecognition'

const DIRECTORY = 'e2e-screenshots'
const READS = 'Answers of the home node'
const SIZES = [['light', 1280, 900], ['dark', 390, 844]] as const

const hasNoSidewaysScroll = (page: Page): Promise<boolean> => page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)

/** Words as wide as in the widest font a machine may draw them with: the fonts of the machines that run this differ by a few percent. A button does not take the spacing of its page. */
const inWideFont = (page: Page): Promise<unknown> => page.locator('.latency, .latency-row').evaluateAll((all: HTMLElement[]) => all.forEach((one) => (one.style.letterSpacing = '0.08em')))

/** The words and numbers of a line that lie over one another, by their text. */
const overlaps = (page: Page): Promise<string[]> =>
  page.evaluate(() =>
    [...document.querySelectorAll('.latency-row')].flatMap((row) => {
      const boxes = [...row.querySelectorAll('.latency-name > span:first-child, .latency-bar, .latency-main, .latency-more')].flatMap((one) => {
        const range = document.createRange()
        range.selectNodeContents(one)
        const { left, right, top, bottom, width } = one.matches('.latency-bar') ? one.getBoundingClientRect() : range.getBoundingClientRect()
        return width === 0 ? [] : [{ left, right, top, bottom, text: one.textContent }]
      })
      return boxes.flatMap((a, at) => boxes.slice(at + 1).filter((b) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom).map((b) => `${a.text} / ${b.text}`))
    }),
  )

test('leads who may not read the times to the settings', async ({ page, request }) => {
  await resetNode(request, { evaluation: true })
  await withStandInRecognition(page)
  await page.goto('/latency')
  await expect(page).toHaveURL(/\/settings/)
  await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible()
  await expect(page.getByText('Latency')).toHaveCount(0)
})

test('is in the menu once a developer asked for it', async ({ page, request }) => {
  await resetNode(request, { metrics: 'usual' })
  await page.goto('/settings?item=developer')
  await page.getByRole('switch', { name: 'Turn on developer features' }).click()
  await page.getByRole('switch', { name: 'Show the latency' }).click()
  await page.getByRole('navigation', { name: 'Main menu' }).getByRole('link', { name: 'Latency' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Latency' })).toBeVisible()
})

test.describe('in a time zone offset by half an hour', () => {
  test.use({ timezoneId: 'Asia/Kolkata' })

  test('keeps the local minute on the hourly plot and in the slider value', async ({ page, request }) => {
    await resetNode(request, { metrics: 'usual' })
    await page.goto('/latency?lang=en')
    const hours = page.getByRole('slider', { name: /95% of each hour/ }).first()
    await expect(hours).toHaveAttribute('aria-valuetext', /:30 [AP]M/)
    await expect(page.locator('.latency-times').first()).toContainText(/:30 [AP]M/)
  })
})

for (const variant of ['usual', 'slow', 'clients'] as const) {
  for (const [theme, width, height] of SIZES) {
    test(`draws the times against their limits (${variant}), in ${theme} at ${width}px, with no sideways scroll`, async ({ page, request }) => {
      mkdirSync(DIRECTORY, { recursive: true })
      await resetNode(request, { metrics: variant })
      await page.setViewportSize({ width, height })
      await page.goto(`/latency?theme=${theme}`)
      await expect(page.getByRole('region', { name: READS })).toBeVisible()
      await expect(page.locator('.latency-top').getByRole('status')).toHaveText(variant === 'usual' ? 'All within the limits' : /1 over the limit/)
      await screenshot(page.locator('.latency'), { path: `${DIRECTORY}/latency-${variant}-${theme}-${width}.png`, animations: 'disabled' })
      expect(await hasNoSidewaysScroll(page)).toBe(true)
    })
  }
}

for (const locale of ['en', 'ja']) {
  test(`keeps each word and number of a line clear of the others at every width, in ${locale}`, async ({ page, request }) => {
    await resetNode(request, { metrics: 'clients' })
    await page.addInitScript((kept) => localStorage.setItem('agency.locale', kept), locale)
    await page.goto('/latency')
    await expect(page.locator('.latency-row')).not.toHaveCount(0)
    await inWideFont(page)
    for (const width of [320, 390, 760, 1100, 1140, 1280]) {
      await page.setViewportSize({ width, height: 900 })
      expect(await overlaps(page), `at ${width}px`).toEqual([])
      expect(await hasNoSidewaysScroll(page), `at ${width}px`).toBe(true)
    }
    // At the narrowest width for columns, even the last bucket must fit beside itself.
    await page.locator('.latency').evaluate((page) => (page.style.width = '620px'))
    await page.locator('.latency-row').first().evaluate((row) => {
      row.style.fontFamily = '"DejaVu Sans", sans-serif'
      for (const cell of [...row.querySelectorAll('.latency-main, .latency-more')].slice(0, 3)) {
        cell.lastChild!.textContent = ' 30,000 ms'
      }
    })
    await expect(page.locator('.latency-row .latency-more').first()).toBeVisible()
    expect(await overlaps(page)).toEqual([])
  })
}

for (const [theme, width, height] of [...SIZES, ['light', 320, 700] as const]) {
  test(`opens a group to its hours, which a pointer reads, in ${theme} at ${width}px, with no sideways scroll`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    await resetNode(request, { metrics: 'slow' })
    await page.setViewportSize({ width, height })
    await page.goto(`/latency?theme=${theme}`)
    const reads = page.getByRole('region', { name: READS })
    const teams = reads.getByRole('button', { name: /^Teams/ })
    // The slowest group comes first in this fixture, so its hours are open on arrival.
    await expect(teams).toHaveAttribute('aria-expanded', 'true')
    await teams.click()
    await expect(teams).toHaveAttribute('aria-expanded', 'false')
    await teams.click()
    const hours = reads.getByRole('slider', { name: '95% of each hour of Teams' })
    await expect(hours).toBeVisible()
    await inWideFont(page)
    const note = hours.locator('.latency-note')
    // At both ends the note stays inside the plot, beyond which the fold cuts it, with the longest time as well.
    for (const x of [2, (await hours.boundingBox())!.width - 2]) {
      await hours.hover({ position: { x, y: 20 } })
      await expect(note).toBeVisible()
      await note.evaluate((one) => (one.querySelector('b')!.textContent = 'over 30,000 ms'))
      const [box, plot] = [(await note.boundingBox())!, (await hours.boundingBox())!]
      expect(box.x).toBeGreaterThanOrEqual(plot.x - 0.5)
      expect(box.x + box.width).toBeLessThanOrEqual(plot.x + plot.width + 0.5)
      expect(await hasNoSidewaysScroll(page)).toBe(true)
    }
    await screenshot(reads, { path: `${DIRECTORY}/latency-hours-${theme}-${width}.png`, animations: 'disabled' })
  })
}
