import { expect, test, type Locator, type Page } from '@playwright/test'
import { pageScrollsSideways, resetNode, trackErrors } from './helpers'

const VIEWPORTS = [{ name: 'desktop', width: 1280, height: 900, hasTouch: false }, { name: 'phone', width: 390, height: 844, hasTouch: true }] as const

let errors: () => string[]
test.beforeEach(async ({ page, request }) => {
  errors = trackErrors(page)
  await resetNode(request, { chart: 'sample', moreOrgs: true })
})
test.afterEach(() => { expect(errors()).toEqual([]) })

/** The viewer holds the root key of every organization but the Club. */
async function isMemberOfClub(page: Page) {
  await page.route('**/api/me', async (route) => {
    const me = await (await route.fetch()).json() as { orgs: { id: string }[] }
    await route.fulfill({ json: { ...me, orgs: me.orgs.map((one) => ({ ...one, isRoot: one.id !== 'club' })) } })
  })
}

/** Twenty organizations more, of four teams each; the first ten of them answer this many milliseconds late. */
async function joinMany(page: Page, late = 0) {
  const ids = Array.from({ length: 20 }, (_, index) => `org-${String(index).padStart(2, '0')}`)
  await page.route('**/api/me', async (route) => {
    const me = await (await route.fetch()).json() as { orgs: object[] }
    await route.fulfill({ json: { ...me, orgs: [...me.orgs, ...ids.map((id) => ({ id, label: `Org ${id.slice(-2)}`, isRoot: false, teams: [] }))] } })
  })
  await page.route(/\/api\/orgs\/org-\d\d\/chart$/, async (route) => {
    const org = route.request().url().match(/org-\d\d/)![0]
    if (late > 0 && org < 'org-10') await new Promise((resolve) => setTimeout(resolve, late))
    await route.fulfill({ json: { org, label: `Org ${org.slice(-2)}`, version: 1, shape: 2, members: [], units: ['a', 'b', 'c', 'd'].map((id) => ({ id, label: `Team ${id}`, holds: { people: 0, agents: 0 } })) } })
  })
}

const partOf = (page: Page, org: string): Locator => page.getByRole('region', { name: org, exact: true })
const LATER = 'The changes of Acme come first'

for (const { name, hasTouch, ...viewport } of VIEWPORTS) {
  test.describe(`at ${name} width`, () => {
    test.use({ hasTouch, viewport })
    /** With a finger on a phone, with the mouse on a wide window. */
    const press = (target: Locator) => (hasTouch ? target.tap() : target.click())

    test('every organization is a row of one tree, under one search and one edit button', async ({ page }) => {
      await page.goto('/org?lang=en')
      for (const org of ['Acme', 'Lab', 'Club']) await expect(partOf(page, org).locator('.org-row .unit-name')).toHaveCSS('font-size', '16px')
      await expect(page.locator('.unit-tree')).toHaveCount(1)
      await expect(page.getByRole('searchbox')).toHaveCount(1)
      const edit = page.getByRole('button', { name: 'Change the organization' })
      await expect(edit).toHaveCount(1)
      await expect(edit).toBeInViewport({ ratio: 1 })
      expect(await pageScrollsSideways(page)).toBe(false)
      await page.getByRole('searchbox').fill('garden')
      await expect(partOf(page, 'Club').getByRole('button', { name: /^Garden/ })).toBeInViewport({ ratio: 1 })
      await expect(partOf(page, 'Acme')).toHaveCount(0)
      await page.getByRole('searchbox').fill('')
      await press(partOf(page, 'Acme').getByRole('button', { name: 'Fold Acme' }))
      await expect(partOf(page, 'Acme').locator('.org-branch')).toHaveCSS('height', '0px')
      await press(partOf(page, 'Lab').getByRole('button', { name: 'Lab', exact: true }))
      await expect(page).toHaveURL(/\/org\/lab\?.*settings=true/)
      await expect(page.getByRole('article', { name: 'Lab settings' })).toBeVisible()
    })

    test('one press begins the editing of each that may be changed, and the first change is kept until it is checked or undone', async ({ page }) => {
      await isMemberOfClub(page)
      await page.goto('/org?lang=en')
      await press(page.getByRole('button', { name: 'Change the organization' }))
      const acme = partOf(page, 'Acme')
      const lab = partOf(page, 'Lab')
      await expect(acme.getByRole('button', { name: 'Add to Acme' })).toBeVisible()
      await expect(lab.getByRole('button', { name: 'Add to Lab' })).toBeVisible()
      await expect(partOf(page, 'Club').getByText('Can’t be changed')).toBeVisible()
      await expect(partOf(page, 'Club').getByRole('button', { name: /^(Add|Take|Move|Change) / })).toHaveCount(0)
      await press(acme.getByRole('button', { name: 'Take App lead out of the team' }))
      const bar = page.locator('.chart-draft')
      await expect(bar).toContainText('1 change')
      await expect(bar).toBeInViewport({ ratio: 1 })
      await expect(lab.getByText(LATER)).toBeVisible()
      await expect(lab.getByRole('button', { name: 'Add to Lab' })).toHaveCount(0)
      expect(await pageScrollsSideways(page)).toBe(false)
      await page.getByRole('searchbox').fill('notebook')
      await expect(bar).toBeInViewport({ ratio: 1 })
      await page.getByRole('searchbox').fill('')
      await press(page.getByRole('button', { name: 'Finish editing' }))
      await expect(bar).toContainText('1 change')
      await press(page.getByRole('button', { name: 'Change the organization' }))
      await press(acme.getByRole('button', { name: 'Bring App lead back' }))
      await expect(bar).toHaveCount(0)
      await expect(lab.getByRole('button', { name: 'Add to Lab' })).toBeVisible()
    })
  })
}

test.describe('on a wide window', () => {
  test.use({ viewport: { width: 1280, height: 640 } })

  test('the keyboard goes from the edit button to the search and then down the rows of one organization after another', async ({ page }) => {
    await page.goto('/org?lang=en')
    for (const org of ['Acme', 'Lab', 'Club']) {
      await partOf(page, org).getByRole('button', { name: `Fold ${org}` }).press('Enter')
      await expect(partOf(page, org).locator('.org-branch')).toHaveAttribute('inert', '')
    }
    await page.getByRole('button', { name: 'Change the organization' }).focus()
    const names: (string | null)[] = []
    for (let step = 0; step < 10; step += 1) {
      await page.keyboard.press('Tab')
      names.push(await page.evaluate(() => document.activeElement?.getAttribute('aria-label') ?? document.activeElement?.textContent ?? null))
    }
    expect(names).toEqual(['Search units and participants', 'Open Acme', 'Acme', 'Show only Acme', 'Open Lab', 'Lab', 'Show only Lab', 'Open Club', 'Club', 'Show only Club'])
  })

  test('the units above the row being read are those of its own organization, and leave with its last row', async ({ page }) => {
    await page.goto('/org?lang=en')
    for (const [org, team] of [['Acme', 'Product'], ['Lab', 'Research'], ['Club', 'Garden']] as const) await expect(partOf(page, org).getByRole('button', { name: new RegExp(`^${team}`) })).toBeAttached()
    const tree = page.locator('.unit-tree')
    const stack = partOf(page, 'Acme').locator('.unit-stack')
    const row = partOf(page, 'Acme').locator('[data-row]').nth(8)
    await tree.evaluate((view, top) => { view.scrollTop = top }, await row.evaluate((one) => (one as HTMLElement).getBoundingClientRect().top - one.closest('.unit-tree')!.getBoundingClientRect().top))
    await expect(stack).toBeVisible()
    // What is opened lands under the units shown here: the organizations further down, which show none, leave their height alone.
    await expect.poll(async () => tree.evaluate((view) => { view.scrollTop += 1; return (view as HTMLElement).style.getPropertyValue('--stack') })).toBe(`${await stack.evaluate((one) => (one as HTMLElement).offsetHeight)}px`)
    /** Scrolls until this much of the end of Acme is left over Lab. */
    const leave = (room: number) => partOf(page, 'Lab').evaluate((part, left) => {
      const view = part.closest('.unit-tree')!
      view.scrollTop += part.getBoundingClientRect().top - view.getBoundingClientRect().top - left
    }, room)
    await leave(60)
    await expect.poll(async () => (await stack.isHidden()) || (await stack.boundingBox())!.y + (await stack.boundingBox())!.height <= (await partOf(page, 'Lab').boundingBox())!.y).toBe(true)
    await leave(20)
    await expect(stack).toBeHidden()
    await expect(partOf(page, 'Lab').locator('.unit-stack')).toBeHidden()
  })

  test('a folded organization that is scrolled out of sight leaves no names of its units for the keyboard', async ({ page }) => {
    await joinMany(page)
    await page.goto('/org?lang=en')
    await expect(partOf(page, 'Org 19').getByRole('button', { name: 'Team d' })).toBeAttached()
    const acme = partOf(page, 'Acme')
    const depths = await acme.locator('[data-row]').evaluateAll((rows) => rows.map((row) => row.getBoundingClientRect().top - row.closest('.unit-tree')!.getBoundingClientRect().top))
    await acme.getByRole('button', { name: 'Fold Acme' }).press('Enter')
    await expect.poll(async () => (await acme.boundingBox())!.height).toBeLessThan(80)
    // To where one of its rows would stand that has units above it.
    await page.locator('.unit-tree').evaluate((view, top) => { view.scrollTop = top }, depths[8] as number)
    await expect.poll(() => page.locator('.unit-tree').evaluate((view) => view.scrollTop)).toBeGreaterThan(200)
    await page.evaluate(() => new Promise((done) => { requestAnimationFrame(() => requestAnimationFrame(done)) }))
    await expect(acme.locator('.unit-stack button')).toHaveCount(0)
  })

  test('nothing is dragged from one organization to another', async ({ page }) => {
    await page.goto('/org?lang=en')
    await page.getByRole('button', { name: 'Change the organization' }).click()
    for (const org of ['Acme', 'Lab']) await partOf(page, org).getByRole('button', { name: `Fold ${org === 'Acme' ? 'Product' : 'Research'}` }).click()
    await expect(partOf(page, 'Lab').getByRole('button', { name: 'Move Notebook' })).toBeVisible()
    await partOf(page, 'Lab').getByRole('button', { name: 'Move Notebook' }).dragTo(partOf(page, 'Acme').getByRole('button', { name: /^Product/ }))
    await expect(page.locator('.chart-draft')).toHaveCount(0)
    await partOf(page, 'Lab').getByRole('button', { name: 'Move Notebook' }).dragTo(partOf(page, 'Lab').getByRole('button', { name: /^Research/ }))
    await expect(page.locator('.chart-draft')).toContainText('1 change')
  })

  test('the open team is in sight among many organizations, however late the others are read', async ({ page }) => {
    await joinMany(page, 600)
    await page.goto('/org/org-15/c?lang=en')
    await expect(partOf(page, 'Org 09').getByRole('button', { name: 'Team d' })).toBeAttached()
    await expect(partOf(page, 'Org 15').locator('.unit-node[aria-current="true"]')).toBeInViewport({ ratio: 1 })
    await expect(page.locator('.unit-node[aria-current="true"]')).toHaveCount(1)
    expect(await pageScrollsSideways(page)).toBe(false)
  })
})
