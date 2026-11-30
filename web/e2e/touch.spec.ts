import { expect, test } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, showFirstRequest, stickingOut, trackErrors } from './helpers'

// What a phone gets: no page that scrolls sideways at the widths of small and large phones, and no
// advice about keys that a touch screen does not have.
const WIDTHS = [375, 430] as const

const ROUTES = [
  { path: '/desk', ready: '.inbox-card' },
  { path: '/overview', ready: 'article.ov-team' },
  { path: '/people', ready: 'article.mate' },
  // With several orgs, /org draws every org in one chart; one org's own chart has its agents.
  { path: '/org', ready: '.orgchart.all .oc-node.team' },
  { path: '/org?org=acme', ready: '.orgchart .oc-node.agent' },
  { path: '/costs', ready: '.columns .column' },
  { path: '/evaluation', ready: '.ev-cols .ev-col' },
  { path: '/live', ready: '.lv-node' },
  { path: '/devices', ready: '.pairing-code' },
] as const

test.use({ hasTouch: true })

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  await resetNode(request, { usage: true, evaluation: true, activity: true, moreOrgs: true })
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

for (const width of WIDTHS) {
  for (const route of ROUTES) {
    test(`${route.path} stays inside the page at ${width}px`, async ({ page }) => {
      await page.setViewportSize({ width, height: 800 })
      await page.goto(route.path)
      await expect(page.locator(route.ready).first()).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      // The menus show all their entries, in a wide font as well (a Linux runner has one wider than a phone's): none has to be scrolled to.
      await page.locator('.mainnav, .subnav, .mainnav a, .subnav a').evaluateAll((all) => all.forEach((one) => (one as HTMLElement).style.setProperty('font-family', "Verdana, 'DejaVu Sans', sans-serif", 'important')))
      const menus = await page.locator('.mainnav, .subnav').evaluateAll((all) => all.map((one) => one.scrollWidth <= one.clientWidth))
      expect(menus.length).toBeGreaterThan(0)
      expect(menus.every(Boolean)).toBe(true)
    })
  }
}

test('a document opened from the pile stays inside the page, with its options and its note', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 800 })
  await page.goto('/desk')
  await page.getByRole('option', { name: /Which database should the app use in production/ }).click()
  await page.locator('label.inbox-option').first().click()
  await page.getByRole('textbox').first().fill('x'.repeat(200))
  expect(await pageScrollsSideways(page)).toBe(false)
  expect(await stickingOut(page)).toEqual([])
})

test('the desk does not tell a touch screen about keys', async ({ page, request }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await enrolBrowser(page, request)
  await page.goto('/desk')
  await showFirstRequest(page)
  await expect(page.getByRole('button', { name: 'Decide', exact: true })).toBeVisible()
  expect(await page.evaluate(() => matchMedia('(hover: none) and (pointer: coarse)').matches)).toBe(true)
  await expect(page.locator('.inbox-keys')).toHaveCount(1)
  await expect(page.locator('.inbox-keys')).toBeHidden()
})

test.describe('with a keyboard', () => {
  test.use({ hasTouch: false })

  test('the desk still advises the keys', async ({ page, request }) => {
    await enrolBrowser(page, request)
    await page.goto('/desk')
    await expect(page.locator('.inbox-keys')).toBeVisible()
    await expect(page.getByText(/Choose an option with a number key/)).toBeVisible()
  })
})

test('a screen of controls does not make a phone zoom in when one is tapped', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  for (const path of ['/desk', '/devices', '/people', '/costs', '/org']) {
    await page.goto(path)
    const sizes = await page.locator('input, select, textarea').evaluateAll((all) => all.map((one) => (parseFloat(getComputedStyle(one).fontSize) < 16 ? one.outerHTML.slice(0, 80) : '')).filter(Boolean))
    expect(sizes, path).toEqual([])
  }
})

for (const route of ROUTES) {
  test(`${route.path} holds a long id or path that cannot break, at 375px`, async ({ page }) => {
    await page.setViewportSize({ width: 375, height: 800 })
    await page.goto(route.path)
    await expect(page.locator(route.ready).first()).toBeVisible()
    // Every line of text gets a word with no place to break, as a path or an id has. A time, a status
    // word, and a percentage are short values we format ourselves, so they are left as they are.
    // The menus are our own words, never an id or a path; they wrap onto rows, and every entry is held in sight by menu-ja.spec.ts.
    await page.evaluate(() => {
      for (const element of Array.from(document.querySelectorAll('main *, .appbar *'))) {
        if (element.children.length === 0 && (element.textContent ?? '').trim() !== '' && element.closest('select, option, button, table, .mainnav, .subnav, .stamp-time, .decided-tag, .fund-pct, .fund-left') === null) {
          element.textContent = `${element.textContent} ${'x'.repeat(70)}`
        }
      }
    })
    expect(await stickingOut(page)).toEqual([])
    expect(await pageScrollsSideways(page)).toBe(false)
  })
}

test('the open request holds a long id or path that cannot break, at 375px, with the bar and the sheet over it', async ({ page, request }) => {
  await enrolBrowser(page, request)
  // A short window, so that the posts reach past the box and the bar is drawn.
  await page.setViewportSize({ width: 375, height: 380 })
  await page.goto('/desk')
  await showFirstRequest(page)
  await page.evaluate(() => {
    for (const element of Array.from(document.querySelectorAll('main *'))) {
      if (element.children.length === 0 && (element.textContent ?? '').trim() !== '' && element.closest('select, option, button, table, textarea, input, label') === null) element.textContent = `${element.textContent} ${'x'.repeat(70)}`
    }
  })
  expect(await stickingOut(page)).toEqual([])
  expect(await pageScrollsSideways(page)).toBe(false)
  // Scrolled past the box, the bar is there, and it opens the box over the posts.
  await page.mouse.wheel(0, 2000)
  const bar = page.getByRole('group', { name: 'Decide or comment' })
  await expect(bar).toBeVisible()
  expect(await pageScrollsSideways(page)).toBe(false)
  await bar.getByRole('button').first().click()
  await expect(page.getByRole('dialog', { name: 'Decide' })).toBeVisible()
  expect(await pageScrollsSideways(page)).toBe(false)
})
