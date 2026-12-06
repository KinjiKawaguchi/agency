import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

// The head of a unit's page: the actions are icons to the right of the tabs (a plus in a circle asks for a task), on every tab, and the page never scrolls sideways at phone width.
const DIRECTORY = 'e2e-screenshots'
const CASES = [
  { locale: 'ja', theme: 'light', viewport: { name: 'wide', width: 1440, height: 900 }, tab: 'state', word: '新しいタスク' },
  { locale: 'ja', theme: 'dark', viewport: { name: 'phone', width: 375, height: 812 }, tab: 'state', word: '新しいタスク' },
  { locale: 'en', theme: 'light', viewport: { name: 'phone', width: 375, height: 812 }, tab: 'tasks', word: 'New task' },
  { locale: 'en', theme: 'dark', viewport: { name: 'wide', width: 1440, height: 900 }, tab: 'tasks', word: 'New task' },
] as const

for (const one of CASES) {
  test(`draws the actions of the head to the right of the tabs, ${one.locale} at ${one.viewport.name} width in ${one.theme}, on the ${one.tab} tab`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    const errors = trackErrors(page)
    await resetNode(request, { tickets: true, chart: 'sample', createTicket: true })
    await page.setViewportSize(one.viewport)
    await page.goto(`/org/acme/app?tab=${one.tab}&lang=${one.locale}&theme=${one.theme}`)
    const button = page.getByRole('group', { name: /Actions of|の操作/ }).getByRole('button', { name: one.word })
    await expect(button).toBeVisible()
    const tabs = await page.getByRole('navigation', { name: /Pages of|のページ/ }).boundingBox()
    const action = await button.boundingBox()
    expect(tabs).not.toBeNull()
    expect(action).not.toBeNull()
    // The icon sits on the tabs' row, to the right of the tabs, and is a target of 44 px on a phone (icons/icons.css).
    expect((action?.x ?? 0) >= (tabs?.x ?? 0) + (tabs?.width ?? 0) - 1).toBe(true)
    expect(action?.width).toBeGreaterThanOrEqual(one.viewport.name === 'phone' ? 44 : 32)
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/unit-head-actions-${one.locale}-${one.viewport.name}-${one.theme}-${one.tab}.png`, animations: 'disabled' })
    expect(errors()).toEqual([])
  })
}
