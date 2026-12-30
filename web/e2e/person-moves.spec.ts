import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, trackErrors } from './helpers'

for (const lang of ['en', 'ja'] as const) {
  test(`a member's page does not fetch events, and keeps the path and waiting state on a phone in ${lang}`, async ({ page, request }) => {
    const errors = trackErrors(page)
    let reads: readonly string[] = []
    page.on('request', (request) => {
      const path = new URL(request.url()).pathname
      if (path.endsWith('/activity') || path.endsWith('/timelines')) reads = [...reads, path]
    })
    await resetNode(request, { chart: 'sample', activity: true, conversations: true, tickets: true, timelines: true })
    await page.route('**/api/orgs/acme/teams/app/view', async (route) => {
      const team = await (await route.fetch()).json()
      await route.fulfill({ json: { ...team, agentParties: [{ name: 'backend', id: 'app-lead' }] } })
    })
    await page.setViewportSize({ width: 390, height: 844 })
    await page.goto(`/org/acme/product?person=alice&lang=${lang}`)
    const bar = page.locator('.unit-head')
    const stateReason = lang === 'ja' ? 'メンバーの状態は、チームのランタイムが返すときだけ出ます。' : 'A member’s state is shown only when the team’s runtime gives it.'
    await expect(bar.getByRole('button', { name: stateReason })).toBeVisible()
    await expect(page.locator('.person-body .who-place')).toBeVisible()
    const single = bar.locator('.place-end')
    expect(await single.evaluate((name) => name.scrollWidth <= name.clientWidth)).toBe(true)
    expect(reads).toEqual([])
    await page.goto(`/org/acme/app?person=app-lead&lang=${lang}`)
    await expect(bar.locator('.person-state[data-state="needs-you"]')).toBeVisible()
    await expect(bar.locator('.person-state[data-state="working"]')).toBeVisible()
    await page.evaluate(() => document.fonts.ready)
    const line = await bar.locator('.person-where').evaluate((where) => {
      const bounds = where.getBoundingClientRect()
      const items = Array.from(where.querySelectorAll('.place-line, .person-state'), (item) => item.getBoundingClientRect())
      const middles = items.map(({ top, bottom }) => (top + bottom) / 2)
      return {
        height: where.closest('.unit-head')?.getBoundingClientRect().height,
        middleSpread: Math.max(...middles) - Math.min(...middles),
        overflow: Math.max(...items.map(({ right }) => right)) - bounds.right,
      }
    })
    expect(line.height).toBe(60)
    expect(line.middleSpread).toBeLessThan(1)
    expect(line.overflow).toBeLessThanOrEqual(0.5)
    await expect(page.locator('.person-body .who-card-asks')).toBeVisible()
    await expect(page.getByRole('heading', { name: lang === 'ja' ? 'タイムライン' : 'Timeline' })).toBeVisible()
    await expect.poll(() => reads.some((path) => path.endsWith('/timelines'))).toBe(true)
    const first = bar.locator('.place-name').first()
    await expect(first).toHaveText('Product')
    expect(await first.evaluate((name) => name.scrollWidth <= name.clientWidth)).toBe(true)
    expect(await first.evaluate((name) => name.getBoundingClientRect().right <= name.parentElement!.getBoundingClientRect().right + 0.5)).toBe(true)
    expect(await pageScrollsSideways(page)).toBe(false)
    await expect(page.getByText(/Recent activity|最近の動き|What they are doing now|いまやっていること/)).toHaveCount(0)
    expect(reads.filter((path) => path.endsWith('/activity'))).toEqual([])
    expect(errors()).toEqual([])
  })
}
