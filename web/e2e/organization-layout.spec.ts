import { expect, test } from '@playwright/test'
import { enrolBrowser, resetNode } from './helpers'

test.use({ serviceWorkers: 'block' })

test('the open team is revealed and highlighted beneath its chart ancestors', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', tickets: true })
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 1280, height: 520 })
  await page.route('**/api/orgs/acme/chart', async (route) => {
    const response = await route.fetch()
    const chart = await response.json()
    const before = Array.from({ length: 24 }, (_, index) => ({
      id: `sample-${index}`, label: `Sample ${index}`, parent: 'product', holds: { agents: 0, people: 0 },
    }))
    const units = chart.units.flatMap((unit: { id: string }) => unit.id === 'product' ? [unit, ...before] : [unit])
    await route.fulfill({ json: { ...chart, units } })
  })
  await page.addInitScript(() => localStorage.setItem('agency.orgchart.folded.acme', '["product"]'))
  await page.goto('/org/acme/app?lang=en')
  const tree = page.locator('.unit-tree')
  const selected = tree.locator('[data-unit="app"] > .unit-node')
  await expect(selected).toHaveAttribute('aria-current', 'true')
  await expect(selected).toBeInViewport()
  expect(await tree.evaluate((element) => element.scrollTop)).toBeGreaterThan(0)
})

test('the narrow chart gives the name room and leaves chat in the open page', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true })
  const agent = { org: 'acme', team: 'app', teamLabel: 'App', talkWith: 'lead', label: 'App lead', isAwaitingReply: false, orgAgent: 'app-lead' }
  await page.route('**/api/conversations', (route) => route.fulfill({ json: { agents: [agent], unavailable: [] } }))
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.goto('/org/acme/app?person=app-lead&lang=en')
  const row = page.locator('.unit-row[data-person="app-lead"]').last()
  await expect(row.locator('.unit-person-name')).toBeVisible()
  await expect(row.locator('.unit-talk')).toBeHidden()
  expect(await row.locator('.unit-person-name').evaluate((name) => {
    const six = document.createRange()
    six.setStart(name.firstChild!, 0)
    six.setEnd(name.firstChild!, 6)
    return name.getBoundingClientRect().right >= six.getBoundingClientRect().right - 1
  })).toBe(true)
  await expect(page.locator('.unit-head .person-talk')).toBeVisible()
  await page.goto('/org?lang=en')
  await expect(page.locator('.unit-talk').first()).toBeVisible()
})

test('the lead badge gives way to the agent name and tools in the narrow editor', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.goto('/org/acme/app?lang=en')
  const row = page.locator('.unit-row[data-unit="app"][data-person="app-lead"]')
  const badge = row.locator('.unit-badge')
  await expect(badge).toBeVisible()
  await page.getByRole('button', { name: 'Change the organization' }).click()
  await expect(row.getByRole('button', { name: 'Move App lead' })).toBeVisible()
  await expect(row.getByRole('button', { name: 'App lead', exact: true })).toBeVisible()
  await expect(badge).toBeHidden()
  await page.getByRole('button', { name: 'Finish editing' }).click()
  await expect(badge).toBeVisible()
})

test('the phone settings pickers open 8 pixels from either side', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/org/acme/app?lang=en')
  await page.getByRole('button', { name: 'Settings of App', exact: true }).click()
  const settings = page.locator('.team-settings')
  for (const title of ['Lead', 'Add a team', 'Add an agent']) {
    if (title === 'Add an agent') await settings.getByRole('tab', { name: 'Agents', exact: true }).click()
    await settings.getByRole('button', { name: title, exact: true }).click()
    const picker = page.getByRole('dialog', { name: title, exact: true })
    await expect(picker).toBeVisible()
    await expect.poll(async () => {
      const box = (await picker.boundingBox())!
      const width = await page.evaluate(() => document.documentElement.clientWidth)
      return [Math.round(box.x), Math.round(width - box.x - box.width)]
    }).toEqual([8, 8])
    await page.keyboard.press('Escape')
    await expect(picker).toBeHidden()
  }
})

test('adding a team and moving an agent appear in the chart beside the settings', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.goto('/org/acme/app?lang=en')
  await page.getByRole('button', { name: 'Settings of App', exact: true }).click()
  const settings = page.locator('.team-settings')
  const tree = page.locator('.unit-tree')
  await settings.getByRole('button', { name: 'Add a team', exact: true }).click()
  const add = page.getByRole('dialog', { name: 'Add a team', exact: true })
  await add.getByRole('searchbox', { name: 'Team name' }).fill('Translations')
  await add.getByRole('searchbox', { name: 'Team name' }).press('Enter')
  await expect(add).toBeHidden()
  await expect(tree.locator('.chart-future').filter({ hasText: 'Translations' })).toContainText('Added')
  await settings.getByRole('tab', { name: 'Agents', exact: true }).click()
  await settings.getByRole('button', { name: 'Add an agent', exact: true }).click()
  await page.getByRole('dialog', { name: 'Add an agent' }).getByRole('button', { name: /Development lead/ }).click()
  await expect(tree.locator('.chart-future').filter({ hasText: 'Development lead' })).toContainText('Moved')
  await expect(tree.locator('[data-gone] [data-person="dev-lead"] .unit-name')).toHaveCSS('text-decoration-line', 'line-through')
})

test('the chart head picker shows the current choice with a face and its team', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await enrolBrowser(page, request)
  await page.goto('/org?lang=en')
  await page.getByRole('button', { name: 'Change the organization' }).click()
  await page.getByRole('button', { name: 'Add to App', exact: true }).click()
  const picker = page.getByRole('dialog', { name: 'Add to App' })
  await picker.getByRole('button', { name: /^Head/ }).click()
  const lead = picker.getByRole('button', { name: /App lead/ })
  await expect(lead).toHaveAttribute('aria-current', 'true')
  await expect(lead.locator('.face')).toBeVisible()
  await expect(lead.locator('.icon')).toBeVisible()
  await expect(picker.locator('.team-picker-tree')).toBeVisible()
  await expect(lead).not.toContainText('app-lead')
})

test('number entry opens above the card and its history has two aligned columns', async ({ page, request }) => {
  await resetNode(request, { chart: 'goals', outcomes: true })
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/org/acme/app?tab=goal&lang=ja')
  const card = page.getByRole('article', { name: 'Activation' })
  const enter = card.getByRole('button', { name: '数値を入れる', exact: true })
  await enter.click()
  const number = page.getByRole('dialog', { name: 'Activationを記録' })
  await expect(number.getByLabel('数字')).toBeFocused()
  await expect(number.getByLabel('日付')).toBeVisible()
  await expect(number.getByRole('button', { name: '保存' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(number).toBeHidden()
  await card.getByRole('button', { name: 'Activationの履歴を見る' }).click()
  const history = card.getByRole('table', { name: '履歴: Activation' })
  await expect(history.getByRole('columnheader')).toHaveText(['日付', '数字'])
  await expect(history.getByRole('columnheader', { name: '日付' })).toHaveCSS('text-align', 'start')
  await expect(history.getByRole('rowheader').first()).toHaveCSS('text-align', 'start')
  await expect(history.getByRole('cell').first()).toHaveCSS('text-align', 'end')
})
