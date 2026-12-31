import { createHash } from 'node:crypto'
import { expect, test, type Locator, type Page } from '@playwright/test'
import type { DraftApproval } from '../../bindings/DraftApproval'
import type { OrgDefinition } from '../../bindings/OrgDefinition'
import { canonicalJson, type Json } from '../src/shared/signed-text'
import { enrolBrowser, pageScrollsSideways, resetNode, trackErrors } from './helpers'

const canonical = (value: unknown) => canonicalJson(value as Json)
const digest = (value: unknown) => createHash('sha256').update(canonical(value)).digest('hex')
const widths = [390, 1280, 1440] as const

async function pressTarget(target: Locator) {
  await target.scrollIntoViewIfNeeded()
  await expect.poll(() => target.evaluate((button) => {
    const bounds = button.getBoundingClientRect()
    return button.contains(document.elementFromPoint(bounds.x + bounds.width / 2, bounds.y + bounds.height / 2))
  })).toBe(true)
  await target.click()
}

async function exerciseTeamFooter(page: Page, width: number, contentHeight: number) {
  const team = page.locator('.team-settings')
  const list = team.locator('.team-content')
  const chat = page.locator('.tw-pill')
  const draft = page.locator('.team-slot .chart-draft')
  const chatBox = (await chat.boundingBox())!
  const draftBox = (await draft.boundingBox())!
  expect(draftBox.x + draftBox.width).toBeLessThan(chatBox.x)
  expect(Math.abs(draftBox.y + draftBox.height / 2 - chatBox.y - chatBox.height / 2)).toBeLessThan(5)
  expect(await list.evaluate(el => el.clientHeight)).toBe(contentHeight)
  await expect(team.getByRole('button', { name: 'Back to chart', exact: true })).toHaveCount(0)
  if (width >= 720) await expect(page.locator('.unit-row[data-unit="app"] .chart-mark')).toHaveText('Changed')

  await pressTarget(team.getByRole('button', { name: '1 change', exact: true }))
  const changes = page.getByRole('dialog', { name: '1 change' })
  await expect(changes).toContainText('Rename the team App (app) to Mobile.')
  await expect(changes.getByRole('button', { name: 'Undo' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(changes).toBeHidden()

  await list.evaluate(el => el.scrollTo({ top: el.scrollHeight }))
  const last = list.getByRole('button', { name: /Why this team can.t be deleted/i })
  await expect(last).toBeInViewport()
  const lastRow = (await list.locator('.team-remove').boundingBox())!
  expect(lastRow.y + lastRow.height).toBeLessThan(draftBox.y)
  await pressTarget(last)
  const why = page.getByRole('dialog', { name: /Why this team can.t be deleted/i })
  await expect(why).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(why).toBeHidden()

  await pressTarget(chat)
  await expect(page.locator('.tw-frame:not(.is-closed)')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(chat).toBeVisible()
  await expect.poll(() => chat.boundingBox()).toEqual(chatBox)
}

async function prompt(page: Page, settingsLine?: string) {
  const sent: DraftApproval[] = []
  await page.route('**/api/about', async (route) => {
    const about = await (await route.fetch()).json()
    await route.fulfill({ json: { ...about, capabilities: [...about.capabilities, 'draftPresence'] } })
  })
  await page.route('**/api/orgs/acme/draft**', async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    const presence = { machine: 'Studio Mac', prompt: 'ready' }
    if (url.pathname.endsWith('/draft') && request.method() === 'GET') {
      const base = await (await route.fetch()).json()
      return route.fulfill({ json: { ...base, presence } })
    }
    if (url.pathname.endsWith('/draft')) {
      const body: OrgDefinition = request.postDataJSON()
      const line = settingsLine ?? `units[mobile]: add ${canonical(body.units!.at(-1))}`
      return route.fulfill({ json: {
        org: body.org, account: body.root.account, root: body.root.publicKey, after: body.version - 1, afterDigest: body.prev,
        draft: digest(body), words: [line], custody: 'browser', presence,
      } })
    }
    if (url.pathname.endsWith('/approve')) sent.push(request.postDataJSON())
    const { body } = sent[0]!.approval
    const code = body.draft.slice(0, 12).match(/.{4}/g)!.join('-')
    await route.fulfill({ status: request.method() === 'POST' ? 202 : 200, json: { org: body.org, once: body.once, code, machine: presence.machine, state: 'waiting' } })
  })
  return sent
}

for (const width of widths) for (const kind of ['team', 'agent']) {
  test(`send just one approval from ${kind} settings at ${width}px`, async ({ page, request }) => {
    const errors = trackErrors(page)
    await page.setViewportSize({ width, height: 900 })
    await resetNode(request, { chart: 'sample', conversations: true })
    await enrolBrowser(page, request)
    const team = kind === 'team'
    const expected = team ? 'units[app].label: "App" → "Mobile"' : 'agents[app-lead].job: add "Review"'
    const sent = await prompt(page, expected)
    await page.goto('/org/acme/app?lang=en' + (team ? '' : '&person=app-lead'))
    await expect(page.locator('.tw-pill')).toBeVisible()
    const button = (name: string) => page.getByRole('button', { name, exact: true })
    await button(team ? 'Settings of App' : 'Settings of App lead').click()
    if (!team) await button('Change job').click()
    const field = page.getByRole('textbox', { name: team ? 'Name' : 'Job', exact: true })
    const contentHeight = team ? await page.locator('.team-content').evaluate(el => el.clientHeight) : 0
    await field.fill(team ? 'Mobile' : 'Review')
    if (!team) await field.press('Enter')
    if (team) await exerciseTeamFooter(page, width, contentHeight)
    else {
      const draft = page.locator('.agent-slot .chart-draft')
      const chat = page.locator('.tw-pill')
      const [bar, pill] = await Promise.all([draft.boundingBox(), chat.boundingBox()])
      expect(bar!.x + bar!.width).toBeLessThan(pill!.x)
      expect(Math.abs(bar!.y + bar!.height / 2 - pill!.y - pill!.height / 2)).toBeLessThan(5)
    }
    await pressTarget(button('Check'))
    const dialog = page.getByRole('dialog', { name: 'Check the changes' })
    await expect(dialog).toContainText(team ? 'Rename the team App (app) to Mobile.' : 'The new job takes effect the next time App lead starts.')
    await expect(button('Approve 1 change')).toBeVisible()
    expect(sent).toHaveLength(0)
    await button('Approve 1 change').click()
    await expect(dialog.getByText(/Compare the code on Studio Mac/)).toBeVisible()
    await expect(dialog.getByText(expected)).toBeVisible()
    expect(sent).toHaveLength(1)
    expect(sent[0]!.approval.body.draft).toBe(digest(sent[0]!.draft))
    expect(await pageScrollsSideways(page)).toBe(false)
    expect(errors()).toEqual([])
  })
}

for (const width of widths) {
  test(`keep the approved draft and its code visible at ${width}px`, async ({ page, request }) => {
    const errors = trackErrors(page)
    await page.setViewportSize({ width, height: 900 })
    await resetNode(request, { chart: 'sample', conversations: true })
    await enrolBrowser(page, request)
    const sent = await prompt(page)
    await page.goto('/org?lang=en')
    await expect(page.locator('.tw-pill')).toBeVisible()
    const button = (name: string) => page.getByRole('button', { name, exact: true })
    await button('Change the organization').click()
    await button('Add to Development').click()
    await button('Subteam').click()
    await page.getByLabel('Team name').fill('Mobile')
    const heading = await page.locator('.org-head').boundingBox()
    const finish = await button('Finish editing').boundingBox()
    const search = await page.locator('.unit-search').boundingBox()
    expect(finish!.y).toBeGreaterThanOrEqual(heading!.y)
    expect(finish!.y + finish!.height).toBeLessThanOrEqual(search!.y)
    await button('Add').click()
    await pressTarget(button('Check'))
    const dialog = page.getByRole('dialog', { name: 'Check the changes' })
    await expect(dialog.getByText(/After approving, allow/)).toBeVisible()
    await expect(button('Approve 1 change')).toBeInViewport()
    expect(sent).toHaveLength(0)
    await button('Approve 1 change').click()
    await expect(dialog.getByText(/Compare the code on Studio Mac/)).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(dialog.getByText(/^units\[mobile\]/)).toBeInViewport()
    await expect(dialog.getByText(digest(sent[0]!.draft).slice(0, 12).match(/.{4}/g)!.join('-'))).toBeInViewport()
    await expect(dialog.getByRole('button')).toHaveCount(0)
    expect(sent).toHaveLength(1)
    expect(await pageScrollsSideways(page)).toBe(false)
    expect(errors()).toEqual([])
  })
}
