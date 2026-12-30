import { expect, test } from '@playwright/test'
import { agentPermissions } from '../src/test/permissions'
import { pageScrollsSideways, resetNode, trackErrors } from './helpers'

for (const lang of ['en', 'ja']) {
  test(`permissions on a member page use only the displayed member and chart version in ${lang}`, async ({ page, request }) => {
    const errors = trackErrors(page)
    await resetNode(request, { chart: 'sample', tickets: true, timelines: true })
    await page.route('**/api/about', async (route) => {
      const about = await (await route.fetch()).json()
      await route.fulfill({ json: { ...about, capabilities: [...about.capabilities, 'orgPermissions'] } })
    })
    const calls: string[] = []
    await page.route('**/api/orgs/acme/permissions/**', async (route) => {
      const req = route.request()
      calls.push(req.method() + ' ' + new URL(req.url()).pathname)
      await route.fulfill({ json: agentPermissions })
    })
    await page.goto(`/org/acme/app?person=app-lead&lang=${lang}`)
    const part = page.getByRole('region', { name: lang === 'ja' ? '権限' : 'Permissions' })
    const change = part.getByRole('button', { name: lang === 'ja' ? /チームの変更/ : /Team changes/ })
    await expect(change).toHaveAttribute('aria-expanded', 'true')
    const holds = part.getByText(lang === 'ja' ? '承認が必要' : 'Needs approval', { exact: true })
    await expect(holds).toHaveCount(5)
    for (const hold of await holds.all()) await expect(hold).toBeVisible()
    const limits = part.getByRole('button', { name: lang === 'ja' ? '上限' : 'Limits' })
    await expect(limits).toHaveAttribute('aria-expanded', 'false')
    await limits.click()
    await expect(part.getByText('1–3', { exact: true })).toBeVisible()
    for (const width of [1280, 390, 320]) {
      await page.setViewportSize({ width, height: 844 })
      await change.scrollIntoViewIfNeeded()
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await part.evaluate((node) => node.scrollWidth <= node.clientWidth)).toBe(true)
    }
    await limits.click()
    await change.focus()
    await page.keyboard.press('Space')
    await expect(change).toHaveAttribute('aria-expanded', 'false')
    await page.goto(`/org/acme/product?person=alice&lang=${lang}`)
    await expect(part.getByRole('status')).toBeVisible()
    await expect(change).toHaveCount(0)
    expect(calls).toEqual(['GET /api/orgs/acme/permissions/agent/app-lead', 'GET /api/orgs/acme/permissions/person/alice'])
    expect(errors()).toEqual([])
  })
}
