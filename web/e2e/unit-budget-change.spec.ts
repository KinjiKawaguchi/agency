import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import type { Me, RootChangeRef } from '../src/api/clientApi'
import { budgetChart, teamBudget } from '../src/test/unitBudget'
import { pageScrollsSideways, resetNode, screenshot } from './helpers'

const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [{ name: 'wide', width: 1440, height: 1000 }, { name: 'phone', width: 390, height: 844 }] as const

async function budgetNode(page: Page, exceeded = ['design']) {
  let held: RootChangeRef[] = []
  await page.route('**/api/about', async route => {
    const response = await route.fetch()
    const about = await response.json()
    await route.fulfill({ json: { ...about, capabilities: [...about.capabilities, 'budget', 'unitBudgets', 'unitBudgetChanges'] } })
  })
  await page.route('**/api/me', async route => {
    const response = await route.fetch()
    const me = await response.json() as Me
    await route.fulfill({ json: { ...me, orgs: me.orgs.map(org => ({ ...org, isRoot: true })), rootChanges: held } })
  })
  await page.route('**/api/orgs/acme/chart', route => route.fulfill({ json: budgetChart }))
  await page.route('**/api/orgs/acme/teams/*/budget', route => route.fulfill({ json: teamBudget(10) }))
  await page.route('**/api/orgs/acme/budget', route => route.fulfill({ json: {
    org: 'acme', weekStart: '2026-11-30', generatedAt: '2026-12-03T00:00:00Z', total: { spentUsd: 10 },
    units: budgetChart.units.map(unit => ({ unit: unit.id, spentUsd: 10, capUsd: unit.id === 'design' ? 100 : 50, state: 'ok', ...(unit.id === 'research' ? { givenUsd: 50 } : unit.id === 'design' ? { givenUsd: 100 } : {}) })),
  } }))
  await page.route('**/api/orgs/acme/units/research/budget', async route => {
    const body = route.request().postDataJSON() as { weeklyBudgetUsd: number }
    held = [{ id: 'budget-1', org: 'acme', kind: 'setUnitBudget', unit: 'research', member: 'alice', weeklyBudgetUsd: body.weeklyBudgetUsd, what: 'set weekly budget of unit research', receivedAt: new Date().toISOString() }]
    await route.fulfill({ status: 202, json: { pending: 'budget-1', message: 'Sign it', exceeded } })
  })
}

for (const viewport of VIEWPORTS) for (const theme of ['light', 'dark'] as const) {
  test(`budget editing, invalid input and a held change at ${viewport.name} width in ${theme}`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    await resetNode(request, { chart: 'sample' })
    await budgetNode(page)
    await page.setViewportSize(viewport)
    await page.goto(`/org/acme/research?tab=budget&lang=ja&theme=${theme}`)
    const heading = page.getByRole('region', { name: '週次予算', exact: true }).locator('.part-head')
    await expect(heading.getByRole('heading', { name: '週次予算' })).toBeVisible()
    const edit = heading.getByRole('button', { name: '編集', exact: true })
    await edit.click()
    const sheet = page.getByRole('dialog', { name: '調査の週次予算' })
    const input = sheet.getByRole('textbox')
    await expect(input).toBeFocused()
    await expect(input).toHaveValue('50')
    await page.keyboard.press('Escape')
    await expect(sheet).not.toBeVisible()
    await expect(edit).toBeFocused()
    await edit.click()
    await input.fill('-1')
    await expect(input).toHaveAccessibleDescription(/0 以上の整数/)
    await expect(sheet.getByRole('button', { name: '変更を送る' })).toBeDisabled()
    await screenshot(page, { path: `${DIRECTORY}/budget-edit-invalid-${viewport.name}-${theme}.png` })
    await input.fill('80')
    await expect(sheet).toContainText('この値だと、配った合計が $130 になり、上のチームの予算 $100 を超えます。変更は送れます。')
    await screenshot(page, { path: `${DIRECTORY}/budget-edit-over-${viewport.name}-${theme}.png` })
    await sheet.getByRole('button', { name: '変更を送る' }).click()
    await expect(sheet).not.toBeVisible()
    await expect(page.locator('.budget-waiting')).toContainText('今の $50 のままです。')
    await expect(page.locator('.budget-waiting')).toContainText('インボックスに出ています。')
    await screenshot(page, { path: `${DIRECTORY}/budget-edit-held-${viewport.name}-${theme}.png` })
    expect(await pageScrollsSideways(page)).toBe(false)
  })
}

for (const viewport of VIEWPORTS) for (const theme of ['light', 'dark'] as const) {
  test(`accepted budget below its children at ${viewport.name} width in ${theme}`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    await resetNode(request, { chart: 'sample' })
    await budgetNode(page, ['research'])
    await page.setViewportSize(viewport)
    await page.goto(`/org/acme/research?tab=budget&lang=ja&theme=${theme}`)
    await page.getByRole('button', { name: '編集', exact: true }).click()
    const sheet = page.getByRole('dialog', { name: '調査の週次予算' })
    await sheet.getByRole('textbox').fill('40')
    await sheet.getByRole('button', { name: '変更を送る' }).click()
    const notice = page.locator('.budget-exceeded')
    await expect(notice).toContainText('署名されると、配った分が、このチームの予算を超えます')
    await expect(notice).toContainText('下のチームの予算の合計 $50、署名後のこのチームの予算 $40。')
    await expect(page.locator('.budget-waiting')).toContainText('今の $50 のままです。')
    await expect(sheet).not.toBeVisible()
    await notice.scrollIntoViewIfNeeded()
    await screenshot(page, { path: `${DIRECTORY}/budget-edit-exceeded-${viewport.name}-${theme}.png` })
    expect(await pageScrollsSideways(page)).toBe(false)
  })
}

for (const locale of ['en', 'ja'] as const) for (const viewport of VIEWPORTS) for (const theme of ['light', 'dark'] as const) {
  test(`busy budget change stays editable (${locale}, ${viewport.name}, ${theme})`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    await resetNode(request, { chart: 'sample' })
    await budgetNode(page)
    const nodeText = 'org acme is being changed by a command on this node; try again in a moment'
    let writes = 0
    await page.route('**/api/orgs/acme/units/research/budget', async route => {
      writes += 1
      await route.fulfill({ status: 503, json: { error: nodeText } })
    })
    await page.addInitScript(theme => window.localStorage.setItem('agency.theme', theme), theme)
    await page.setViewportSize(viewport)
    await page.goto(`/org/acme/research?tab=budget&lang=${locale}`)
    await page.getByRole('button', { name: locale === 'ja' ? '編集' : 'Edit', exact: true }).click()
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
    const sheet = page.getByRole('dialog')
    const input = sheet.getByRole('textbox')
    const submit = sheet.getByRole('button', { name: locale === 'ja' ? '変更を送る' : 'Ask for the change' })
    await input.fill('60'); await submit.click()
    await expect(sheet.getByRole('status')).toHaveText(locale === 'ja'
      ? 'ノードがいま、受け取れません。少し待って、もう一度送ってください。'
      : 'The node cannot take it right now. Wait a moment and send this again.')
    await expect(sheet).not.toContainText(nodeText)
    await expect(input).toHaveValue('60'); await expect(input).toBeEnabled(); await expect(submit).toBeEnabled()
    await screenshot(page, { path: `${DIRECTORY}/budget-busy-${locale}-${viewport.name}-${theme}.png` })
    expect(await pageScrollsSideways(page)).toBe(false)
    await submit.click()
    await expect.poll(() => writes).toBe(2)
  })
}
