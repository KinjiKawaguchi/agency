import { expect, test, type Page } from '@playwright/test'
import { acceptedEnvelopes, enrolBrowser, resetNode, trackErrors } from './helpers'

// The requests one after another: what can be done stands at the foot of the window, whatever is read over it, and nothing goes out before its five seconds are over.
let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  await resetNode(request, { requestHolds: true })
  errors = trackErrors(page)
  await enrolBrowser(page, request)
  await page.emulateMedia({ reducedMotion: 'reduce' })
})
test.afterEach(() => {
  expect(errors()).toEqual([])
})

const PROPOSAL = 'Add a second frontend agent'
const run = (page: Page) => page.getByRole('dialog', { name: 'One by one' })

/** Opens the screen at a request. */
async function start(page: Page, wanted = PROPOSAL): Promise<void> {
  await page.goto('/desk')
  await page.getByRole('button', { name: 'One by one' }).click()
  const title = run(page).getByRole('heading', { level: 2 })
  await expect(title).toBeVisible()
  for (let turn = 0; turn < 3 && (await title.textContent()) !== wanted; turn += 1) {
    const before = await title.textContent()
    await run(page).getByRole('button', { name: /^Skip/ }).click()
    await expect(title).not.toHaveText(before ?? '')
  }
  await expect(title).toHaveText(wanted)
}

test('the field shows the page through it and only a ready reply looks active', async ({ page }) => {
  await start(page, 'Which database should the app use in production?')
  const add = run(page).getByRole('button', { name: 'Add a comment' })
  await add.click()
  const field = run(page).getByRole('textbox')
  const reply = run(page).getByRole('button', { name: 'Reply', exact: true })
  await expect(reply).toBeDisabled()
  await expect(reply).toHaveCSS('opacity', '0.5')
  await expect(field).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)')
  await expect(field).toHaveCSS('border-top-width', '1px')
  await expect(field).toHaveCSS('border-top-style', 'solid')
  await field.fill('Keep the current one.')
  await expect(reply).toBeEnabled()
  await expect(reply).toHaveCSS('opacity', '1')
})

test('who takes a comment is read with the keyboard, and Escape closes that note, then the comments', async ({ page }) => {
  await start(page)
  await run(page).locator('.request-comments > button').click()
  const comments = page.getByRole('complementary', { name: 'Comments' })
  const mark = comments.getByRole('button', { name: 'Which devices can send comments' })
  const note = page.getByRole('dialog', { name: 'Which devices can send comments' })
  await mark.focus()
  await page.keyboard.press('Enter')
  await expect(note).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(note).toBeHidden()
  await expect(comments).toBeVisible()
  await expect(mark).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(comments.getByRole('button', { name: 'Close' })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(comments).toBeHidden()
  await expect(run(page)).toBeVisible()
})

for (const [name, size] of [['a wide window', { width: 1280, height: 800 }], ['a phone', { width: 390, height: 780 }]] as const) {
  test(`keeps what can be done in sight in ${name}, and goes on at a press`, async ({ page, request }) => {
    await page.setViewportSize(size)
    await start(page)
    const approve = run(page).getByRole('button', { name: /Approve/ })
    const skip = run(page).getByRole('button', { name: /^Skip/ })
    for (const one of [approve, skip, run(page).getByRole('button', { name: 'Put off' })]) await expect(one).toBeInViewport({ ratio: 1 })
    // It has the window: neither the menu nor the bar of the entries stands over it.
    const box = (await run(page).boundingBox())!
    expect([box.x, box.y, box.width, box.height]).toEqual([0, 0, size.width, size.height])
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true)
    const isOnTop = await skip.evaluate((one) => {
      const { x, y, width, height } = one.getBoundingClientRect()
      return one.contains(document.elementFromPoint(x + width / 2, y + height / 2))
    })
    expect(isOnTop).toBe(true)

    await approve.click()
    const said = run(page).getByText('Decided on “Approve”')
    await expect(said).toBeInViewport({ ratio: 1 })
    await expect(run(page).getByRole('heading', { level: 2 })).not.toHaveText(PROPOSAL)
    // What was said covers nothing of the next request.
    const [foot, next] = [(await run(page).locator('.run-last').boundingBox())!, (await run(page).locator('.run-one').boundingBox())!]
    expect(foot.y + foot.height).toBeLessThanOrEqual(next.y)
    expect(await acceptedEnvelopes(request)).toBe(0)
    await expect.poll(() => acceptedEnvelopes(request), { timeout: 9000 }).toBe(1)
    await expect(said).toHaveCount(0)
  })
}

test('sends nothing where the page is loaded again within the five seconds, and says so', async ({ page, request }) => {
  await start(page)
  await run(page).getByRole('button', { name: /Approve/ }).click()
  await expect(run(page).getByText('Decided on “Approve”')).toBeVisible()
  await page.reload()
  await expect(page.getByText(`Your choice on “${PROPOSAL}” was not sent. The request is still in the inbox.`)).toBeVisible()
  await expect(page.getByRole('option', { name: new RegExp(PROPOSAL) })).toBeVisible()
  // Longer than an answer is held back.
  await page.waitForTimeout(6000)
  expect(await acceptedEnvelopes(request)).toBe(0)
})
