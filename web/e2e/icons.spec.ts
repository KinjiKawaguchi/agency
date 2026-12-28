import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { ICON_NAMES, NOT_ADOPTED, STATE_KINDS } from '../src/icons/names'
import { resetNode, trackErrors, screenshot } from './helpers'

// The icon set is one sprite in the page and one drawing for each icon (design/icons). These specs run it in a real browser, under the page's policy, and keep a catalog of the icons and the
// state marks in light and dark, at the size a control draws them, as the screenshot a reviewer looks at.
const DIRECTORY = 'e2e-screenshots'

let errors: () => string[]

test.beforeAll(() => mkdirSync(DIRECTORY, { recursive: true }))
test.beforeEach(({ page }) => {
  errors = trackErrors(page)
})
test.afterEach(() => {
  expect(errors()).toEqual([])
})

test('the page holds the sprite once, with every icon and state mark, and nothing that is not adopted', async ({ page, request }) => {
  await resetNode(request, {})
  await page.goto('/desk')
  await expect(page.locator('svg.icon-sprite')).toHaveCount(1)
  // The drawings of the pages' icons come in a file of their own, beside the page.
  await expect(page.locator('svg.icon-sprite symbol')).toHaveCount(ICON_NAMES.length + STATE_KINDS.length)
  for (const name of ICON_NAMES) await expect(page.locator(`svg.icon-sprite symbol#i-${name}`)).toHaveCount(1)
  for (const name of NOT_ADOPTED) await expect(page.locator(`svg.icon-sprite symbol#i-${name}`)).toHaveCount(0)
  await expect(page.locator('svg.icon-sprite')).toHaveAttribute('aria-hidden', 'true')
})

for (const theme of ['light', 'dark'] as const) {
  test(`draws every icon and state mark at its size, in ${theme}`, async ({ page, request }) => {
    await resetNode(request, {})
    await page.setViewportSize({ width: 900, height: 420 })
    await page.goto(`/desk?theme=${theme}`)
    await expect(page.locator('svg.icon-sprite symbol')).toHaveCount(ICON_NAMES.length + STATE_KINDS.length)
    // A catalog in the page, made of what the components make: an icon, an icon button, a state mark and a person or an agent with theirs.
    const sizes = await page.evaluate((names) => {
      const host = document.createElement('div')
      host.id = 'catalog'
      host.className = 'catalog'
      host.setAttribute('role', 'presentation')
      const icon = (name: string) => `<svg class="icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><use href="#i-${name}"/></svg>`
      const mark = (kind: string) => `<svg class="state-mark is-${kind}" viewBox="0 0 24 24" role="img" aria-label="${kind}" focusable="false"><circle class="state-ring" cx="12" cy="12" r="8"/><use href="#state-${kind}"/></svg>`
      host.innerHTML = [
        ...names.map((name) => `<button type="button" class="icon-button" title="${name}" aria-label="${name}">${icon(name)}</button>`),
        `<span class="participant-mark">${icon('agent')}${mark('working')}</span>`,
        `<span class="participant-mark">${icon('agent')}${mark('idle')}</span>`,
        `<span class="participant-mark is-away">${icon('agent')}${mark('away')}</span>`,
        `<span class="participant-mark">${icon('person')}${mark('working')}</span>`,
      ].join('')
      host.style.cssText = 'position:fixed;left:180px;top:70px;z-index:99;display:flex;flex-wrap:wrap;gap:10px;max-width:640px;padding:16px;background:var(--panel);color:var(--ink);border:1px solid var(--border)'
      document.body.appendChild(host)
      return Array.from(host.querySelectorAll('svg.icon')).map((svg) => {
        const box = (svg as SVGGraphicsElement).getBoundingClientRect()
        return { width: Math.round(box.width), height: Math.round(box.height) }
      })
    }, ICON_NAMES)
    expect(sizes.every((size) => size.width === 20 && size.height === 20)).toBe(true)
    // Every drawing has something to draw: a stroke or a fill that the browser painted (its instance has a box).
    const empty = await page.evaluate(() => Array.from(document.querySelectorAll('#catalog button svg.icon')).filter((svg) => (svg.querySelector('use') as SVGUseElement).getBBox().width === 0).length)
    expect(empty).toBe(0)
    // The catalog is seen whole: nothing of it is behind the page's own parts (a screenshot that hides an icon shows nothing of it).
    const covered = await page.evaluate(() => Array.from(document.querySelectorAll('#catalog button svg.icon')).filter((svg) => {
      const box = svg.getBoundingClientRect()
      return !document.getElementById('catalog')!.contains(document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2))
    }).length)
    expect(covered).toBe(0)
    await page.waitForTimeout(300)
    await screenshot(page, { path: `${DIRECTORY}/icons-${theme}.png`, animations: 'disabled' })
  })
}
