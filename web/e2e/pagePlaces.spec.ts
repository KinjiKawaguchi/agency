import { expect, test, type Page } from '@playwright/test'
import { FRAME, REQUEST } from './pageHarness'
import { openInApp, usePageRules } from './pageRun'

// The places of a request's page and its one message, with the real relay and guard in Chromium (docs/protocol.md, "Request pages", "Places and the page's recommendation"): the relay lists the places of
// the cleaned page; while the owner picks, a press in the page is the owner's pick and none of the page's own handlers sees it; a place the page names by itself, outside a pick or not listed, is not
// taken; Escape in the page ends a pick; a place is shown on the owner's asking; and the option the page recommends is marked as the page's and picks nothing.
usePageRules()

const PAGE = `<!doctype html><html><head><title>t</title></head><body>
<section id="cost"><h2>Cost per month</h2><p id="cost-body">Two agents cost more.</p><input type="checkbox" id="check"></section>
<div style="height:3000px"></div>
<section id="option-approve"><h2>Approve</h2><p id="far">Far down the page.</p></section>
<p id="clicks">0</p>
<script>
  var clicks = 0
  document.addEventListener('click', function () { clicks += 1; document.getElementById('clicks').textContent = String(clicks) }, true)
  window.addEventListener('click', function () { clicks += 1; document.getElementById('clicks').textContent = String(clicks) })
  window.addEventListener('message', function (event) {
    if (event.data === 'forge') parent.postMessage('agency-page-picked cost', '*')
    if (event.data === 'forge-unlisted') parent.postMessage('agency-page-picked clicks', '*')
    if (event.data === 'recommend') parent.postMessage({ agency: 'recommend', option: 'approve' }, '*')
    if (event.data === 'self-pick') window.postMessage('agency-page-pick ["cost"]', '*')
    if (event.data === 'forge-boxes') parent.postMessage('agency-page-boxes [["clicks",10,10,100,20]]', '*')
  })
</script>
</body></html>`

const nested = (page: Page) => page.frameLocator(FRAME).frameLocator('iframe')
const tools = (page: Page) => page.getByRole('group', { name: 'Comment and decide' })
const about = (page: Page) => page.getByRole('combobox', { name: 'About a place of the page' })

const POSITIONS = '<!doctype html><title>Options</title><section id="cost"><h2>Cost per month</h2><p>A choice between two costs.</p></section><section id="timing"><h2>Timing</h2><p>A choice between two dates.</p></section>'

test('offers a drawer section picker on keyboard focus', async ({ page }) => {
  await openInApp(page, POSITIONS)
  const comments = tools(page).getByRole('button', { name: /^Add a comment(?: \(\d+\))?$/ })
  // Start at the header control just as if the viewer tabbed there before opening the drawer.
  await comments.press('Enter')
  const picker = about(page)
  const drawer = page.getByRole('complementary', { name: 'Comments' })
  const wrapper = drawer.locator('.inbox-place-picker')
  await expect(wrapper).toHaveCSS('clip-path', 'inset(50%)')
  await drawer.getByRole('button', { name: 'Close', exact: true }).focus()
  for (let i = 0; i < 15 && !(await picker.evaluate((el) => el === document.activeElement)); i++) {
    await page.keyboard.press('Tab')
  }
  await expect(picker).toBeFocused()
  await expect(wrapper).toHaveCSS('clip-path', 'none')
  await page.keyboard.press('End')
  await expect(picker).toHaveValue('timing')
  await page.keyboard.press('Tab')
  await expect(wrapper).toHaveCSS('clip-path', 'inset(50%)')
})

/** Presses the words of the first place: its box runs on under the menu to decide, which lies over the page's right side. */
const pressText = (page: Page) => nested(page).locator('#cost-body').click({ position: { x: 20, y: 8 } })

/** Has the page's own script post a message to itself, as it could at any time. */
const pageDoes = (page: Page, word: string) => nested(page).locator('body').evaluate((_, said) => window.postMessage(said, '*'), word)

async function openDecide(page: Page, html = PAGE): Promise<void> {
  await openInApp(page, html)
  await expect(nested(page).locator('#cost-body')).toBeVisible()
  await tools(page).getByRole('button', { name: 'Decide' }).first().click()
}

/** Opens the menu to decide and chooses an option: the words, and the place they are about, open under it. */
async function openWords(page: Page): Promise<void> {
  await openDecide(page)
  await page.locator('label.inbox-option').filter({ hasText: 'Approve' }).click()
}

test.describe('the places of a request’s page', () => {
  test('are listed from the page, and a press in the page picks one without the page’s own handlers seeing it', async ({ page }) => {
    await openWords(page)
    await expect(about(page).locator('option')).toHaveText(['The whole request', 'Cost per month', 'Approve'])
    await page.getByRole('button', { name: 'Pick a place in the page' }).click()
    await pressText(page)
    await expect(about(page)).toHaveValue('cost')
    await expect(nested(page).locator('#clicks')).toHaveText('0')
    // A press in a pick does nothing of the page's: a box in a place is not ticked by it.
    await page.getByRole('button', { name: 'Pick a place in the page' }).click()
    await nested(page).locator('#check').click()
    await expect(nested(page).locator('#check')).not.toBeChecked()
    await expect(nested(page).locator('#clicks')).toHaveText('0')
    // The pick is over: a press is the page's own again.
    await pressText(page)
    await expect(nested(page).locator('#clicks')).toHaveText('2')
    await expect(about(page)).toHaveValue('cost')
  })

  test('takes no place the page names by itself, outside a pick or one that is not listed, and the page cannot start a pick', async ({ page }) => {
    await openWords(page)
    await pageDoes(page, 'self-pick')
    await page.waitForTimeout(300)
    await pressText(page)
    await expect(nested(page).locator('#clicks')).toHaveText('2')
    await pageDoes(page, 'forge')
    await page.waitForTimeout(300)
    await expect(about(page)).toHaveValue('')
    await page.getByRole('button', { name: 'Pick a place in the page' }).click()
    await pageDoes(page, 'forge-unlisted')
    await page.waitForTimeout(300)
    await expect(about(page)).toHaveValue('')
  })

  test('ends a pick with Escape in the page, and in the app', async ({ page }) => {
    await openWords(page)
    const picking = page.getByText('Press a place in the page. Escape in the page stops.')
    await page.getByRole('button', { name: 'Pick a place in the page' }).click()
    await expect(picking).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(picking).toBeHidden()
    await page.getByRole('button', { name: 'Pick a place in the page' }).click()
    await expect(picking).toBeVisible()
    // The page's frame has the focus, as after the owner looked around in it.
    await nested(page).locator('body').evaluate(() => {
      document.body.tabIndex = -1
      document.body.focus()
    })
    await nested(page).locator('body').press('a')
    await page.waitForTimeout(300)
    await expect(picking).toBeVisible()
    await nested(page).locator('body').press('Escape')
    await expect(picking).toBeHidden()
    await pressText(page)
    await expect(about(page)).toHaveValue('')
    await expect(nested(page).locator('#clicks')).toHaveText('2')
  })

  test('can be commented on one after another in the comment mode, and Escape ends it', async ({ page }) => {
    await openInApp(page, POSITIONS)
    const mode = tools(page).getByRole('button', { name: 'Comment mode' })
    const how = page.getByText('Press the part of the page your comment is about. Escape stops.')
    const boxAbout = (heading: string) => page.getByRole('region', { name: `About “${heading}”` })
    const field = (heading: string) => boxAbout(heading).getByRole('textbox', { name: 'Comment' })
    await mode.click()
    await expect(how).toBeVisible()
    await nested(page).getByText('A choice between two costs.').click()
    await expect(field('Cost per month')).toBeFocused()
    // While its box is open, a press in the page moves nothing.
    await nested(page).getByText('A choice between two dates.').click({ position: { x: 4, y: 8 } })
    await page.waitForTimeout(300)
    await expect(boxAbout('Cost per month')).toBeVisible()
    await field('Cost per month').press('Escape')
    await expect(boxAbout('Cost per month')).toBeHidden()
    await expect(mode).toHaveAttribute('aria-pressed', 'true')
    await expect(how).toBeVisible()
    await nested(page).getByText('A choice between two dates.').click({ position: { x: 4, y: 8 } })
    await expect(field('Timing')).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(boxAbout('Timing')).toBeHidden()
    await expect(how).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(mode).toHaveAttribute('aria-pressed', 'false')
    await expect(how).toBeHidden()
  })

  test('shows the place of a comment in the page when the owner asks, and draws its pin on the place as the page scrolls', async ({ page }) => {
    await page.route('**/api/orgs/*/teams/*/view', async (route) => {
      const response = await route.fetch()
      const body = (await response.json()) as { view: { requests: Array<{ id: string; explanation?: Record<string, unknown>; thread?: unknown[] }> } }
      for (const request of body.view.requests) {
        if (request.explanation === undefined) continue
        request.explanation['page'] = { html: PAGE, fallback: 'The page says: choose the first.' }
        request.thread = [{ from: 'alice', by: 'alice', text: '[place #option-approve: Approve]\nWhy so far down?', at: '2026-12-10T09:00:00Z' }]
      }
      await route.fulfill({ response, json: body })
    })
    await page.goto(`/desk?item=${REQUEST}`)
    await expect(nested(page).locator('#cost-body')).toBeVisible({ timeout: 15_000 })
    await expect(nested(page).locator('#far')).not.toBeInViewport()
    await tools(page).getByRole('button', { name: 'Add a comment (1)' }).click()
    const pin = page.getByRole('button', { name: '1 comment on “Approve”' })
    // The place is out of sight: its pin is clipped away with it.
    await expect(pin).not.toBeInViewport()
    await page.getByRole('button', { name: '“Approve”', exact: true }).click()
    await expect(nested(page).locator('#far')).toBeInViewport()
    // The guard says where the place is now, and the app's pin stands at its top right corner, over the frame and outside it.
    await expect(pin).toBeInViewport()
    const frame = (await page.locator(FRAME).boundingBox())!
    const place = (await nested(page).locator('#option-approve').boundingBox())!
    // Measured by the pin's centre, which stays where it is while a marked pin is drawn larger.
    const centre = async () => {
      const box = (await pin.boundingBox())!
      return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
    }
    await expect.poll(async () => Math.round((await centre()).y - (place.y - 12 + 13))).toBe(0)
    expect(Math.abs((await centre()).x - (place.x + place.width - 28 + 13))).toBeLessThan(2)
    const box = (await pin.boundingBox())!
    expect(box.x + box.width).toBeLessThanOrEqual(frame.x + frame.width)
    await pin.click()
    await expect(page.locator('#page-comment-1')).toHaveClass(/is-marked/)
  })

  test('draws no pin for a box the page says of a place that is not listed', async ({ page }) => {
    await page.route('**/api/orgs/*/teams/*/view', async (route) => {
      const response = await route.fetch()
      const body = (await response.json()) as { view: { requests: Array<{ id: string; explanation?: Record<string, unknown>; thread?: unknown[] }> } }
      for (const request of body.view.requests) {
        if (request.explanation === undefined) continue
        request.explanation['page'] = { html: PAGE, fallback: 'The page says: choose the first.' }
        request.thread = [{ from: 'alice', by: 'alice', text: '[place #clicks: Clicks]\nNot a place.', at: '2026-12-10T09:00:00Z' }]
      }
      await route.fulfill({ response, json: body })
    })
    await page.goto(`/desk?item=${REQUEST}`)
    await expect(nested(page).locator('#cost-body')).toBeVisible({ timeout: 15_000 })
    await pageDoes(page, 'forge-boxes')
    await page.waitForTimeout(500)
    await expect(page.locator('.page-pin')).toHaveCount(0)
  })
})

test.describe('what a request’s page recommends', () => {
  test('is told as the page’s, as a mark on its option, and picks nothing', async ({ page }) => {
    await openDecide(page)
    await pageDoes(page, 'recommend')
    await expect(page.locator('label.inbox-option').filter({ hasText: 'Approve' }).getByText('The page recommends')).toBeVisible()
    await expect(page.getByRole('checkbox', { name: /Approve/ })).not.toBeChecked()
  })
})
