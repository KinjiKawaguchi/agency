import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { pageScrollsSideways, resetNode, screenshot } from './helpers'

// The Japanese names of the menu say what each screen is for (docs/glossary.md, "Menu and screen names"); the menu has to hold them at every width.
const DIRECTORY = 'e2e-screenshots'

/** Every entry of both menus lies inside the screen, whole: a menu that scrolls sideways leaves some out of sight. */
async function expectEveryEntryInSight(page: Page, width: number): Promise<void> {
  const links = page.locator('.mainnav a, .subnav a')
  expect(await links.count()).toBeGreaterThan(4)
  for (const link of await links.all()) {
    const box = (await link.boundingBox())!
    expect(box.x, await link.innerText()).toBeGreaterThanOrEqual(0)
    expect(box.x + box.width, await link.innerText()).toBeLessThanOrEqual(width)
  }
}

for (const [theme, width, height] of [['light', 1280, 800], ['dark', 1280, 800], ['light', 390, 844], ['dark', 390, 844]] as const) {
  test(`names the menu and its groups in Japanese, in ${theme} at ${width}px, with nothing cut off or scrolling sideways`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    await resetNode(request, { evaluation: true, outcomes: true, members: true, history: 3 })
    await page.setViewportSize({ width, height })
    await page.goto(`/org?lang=ja&theme=${theme}`)
    const main = page.getByRole('navigation', { name: 'メインメニュー' })
    await expect(main).toBeVisible()
    for (const name of ['インボックス', '会話', '組織', '設定']) await expect(main.getByRole('link', { name })).toBeVisible()
    const group = page.getByRole('navigation', { name: '組織のページ' })
    for (const name of ['単位', 'メンバーの作業状況', 'チームの状況']) await expect(group.getByRole('link', { name })).toBeVisible()
    await expectEveryEntryInSight(page, width)
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/menu-ja-organization-${theme}-${width}.png`, clip: { x: 0, y: 0, width, height: 240 }, animations: 'disabled' })
    await page.goto(`/evaluation?lang=ja&theme=${theme}`)
    const results = page.getByRole('navigation', { name: '組織のページ' })
    for (const name of ['ライブ', 'KPI']) await expect(results.getByRole('link', { name })).toBeVisible()
    for (const name of ['費用', '評価']) await expect(results.getByRole('link', { name })).toHaveCount(0)
    await expectEveryEntryInSight(page, width)
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/menu-ja-results-${theme}-${width}.png`, clip: { x: 0, y: 0, width, height: 240 }, animations: 'disabled' })
  })
}
