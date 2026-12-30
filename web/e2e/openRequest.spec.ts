import { expect, test, type Page } from '@playwright/test'
import { decisionsTaken, enrolBrowser, openDecide, PROPOSAL_AT, resetNode, trackErrors, withLongText } from './helpers'

// What an open request keeps in view: its last words and its buttons beside the chat's button, which floats over the page, and its head behind the confirmation, which does not name the request itself.
const PROPOSAL = 'Add a second frontend agent'

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  await resetNode(request, { conversations: true })
  errors = trackErrors(page)
  await enrolBrowser(page, request)
  await page.emulateMedia({ reducedMotion: 'reduce' })
})
test.afterEach(() => {
  expect(errors()).toEqual([])
})

for (const [lang, label] of [['en', 'Agent key (revoked)'], ['ja', 'エージェントの鍵（取り消し済み）']] as const) {
  test(`a revoked key mark leaves room for the author and time on a phone in ${lang}`, async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 })
    await page.route('**/api/orgs/acme/teams/app/view', async (route) => {
      const response = await route.fetch()
      const body = await response.json() as { view: { requests: { title: string }[] } }
      const requests = body.view.requests.map((request) => request.title === PROPOSAL ? { ...request, via: 'revoked-agent-key' } : request)
      await route.fulfill({ response, json: { ...body, view: { ...body.view, requests } } })
    })
    await page.goto(`${PROPOSAL_AT}&lang=${lang}`)
    const head = page.locator('.request-head')
    const mark = head.getByRole('img', { name: label })
    const who = head.getByRole('button', { name: 'Lead' })
    await expect(mark).toBeVisible()
    await expect(who).toBeVisible()
    expect(await who.locator('.request-from').evaluate((name) => name.scrollWidth <= name.clientWidth)).toBe(true)
    const [badge, author, time, tools] = await Promise.all([
      mark.boundingBox(),
      who.boundingBox(),
      head.locator('.request-when').boundingBox(),
      head.locator('.request-head-act').boundingBox(),
    ])
    expect(author!.x + author!.width).toBeLessThanOrEqual(time!.x)
    expect(time!.x + time!.width).toBeLessThanOrEqual(badge!.x)
    expect(badge!.x + badge!.width).toBeLessThanOrEqual(tools!.x)
  })
}

/** A title as long as one may be: 200 characters. */
const LONG = `${'A title that its author wrote as long as a title may be, so that no head has the room for it. '.repeat(3).slice(0, 190).trimEnd()} the end`.padEnd(200, '.')

/** One that has room in the head of a wide window, and in no narrower one. */
const MIDDLING = 'Add a second frontend agent before the release goes out'

/** Gives the proposal another title. */
async function withTitle(page: Page, title: string): Promise<void> {
  await page.route('**/api/orgs/*/teams/*/view', async (route) => {
    const response = await route.fetch()
    const body = (await response.json()) as { view: { requests: { title: string }[] } }
    const requests = body.view.requests.map((request) => (request.title === PROPOSAL ? { ...request, title } : request))
    await route.fulfill({ response, json: { ...body, view: { ...body.view, requests } } })
  })
}

/** The whole title over the text, and whether all of it is drawn in view: none of its lines past the box, the box in the window and under the head. */
const wholeTitle = (page: Page) => page.locator('.request-scroll > .request-whole-title')
const isDrawnWhole = (page: Page): Promise<boolean> =>
  wholeTitle(page).evaluate((line) => {
    const box = line.getBoundingClientRect()
    const head = document.querySelector('.request-head') as HTMLElement
    return line.scrollWidth <= line.clientWidth && line.scrollHeight <= line.clientHeight && box.top >= head.getBoundingClientRect().bottom - 1 && box.bottom <= window.innerHeight && box.right <= window.innerWidth
  })

/** Scrolls what the author wrote to its end, and says whether there was anything to scroll. */
const toTheEnd = (page: Page): Promise<boolean> =>
  page.locator('.request-scroll').evaluate((scroll) => {
    scroll.scrollTop = scroll.scrollHeight
    return scroll.scrollTop > 0
  })

/** The words and the buttons of the open request that lie under the chat's button. */
const underTheChat = (page: Page): Promise<string[]> =>
  page.locator('.tw-pill').evaluate((pill) => {
    const over = pill.getBoundingClientRect()
    const isUnder = ({ left, right, top, bottom, width }: DOMRect): boolean => width > 0 && left < over.right && right > over.left && top < over.bottom && bottom > over.top
    const request = document.querySelector('.is-request') as HTMLElement
    const words = document.createTreeWalker(request, NodeFilter.SHOW_TEXT)
    const found: string[] = []
    while (words.nextNode() !== null) {
      const range = document.createRange()
      range.selectNodeContents(words.currentNode)
      if ([...range.getClientRects()].some(isUnder)) found.push(words.currentNode.textContent ?? '')
    }
    for (const button of request.querySelectorAll('button')) if (isUnder(button.getBoundingClientRect())) found.push(button.getAttribute('aria-label') ?? button.textContent ?? 'a button')
    return found
  })

for (const { width, height } of [{ width: 390, height: 844 }, { width: 1280, height: 800 }]) {
  test(`the end of a request is read beside the button of the chat, ${width} wide`, async ({ page }) => {
    await withLongText(page)
    await page.setViewportSize({ width, height })
    await page.goto(PROPOSAL_AT)
    await expect(page.getByRole('heading', { level: 2, name: PROPOSAL })).toBeVisible()
    await expect(page.locator('.tw-pill')).toBeVisible()
    await expect(page.getByText('Paragraph 24 of', { exact: false })).toBeAttached()
    expect(await toTheEnd(page)).toBe(true)
    await expect.poll(() => underTheChat(page)).toEqual([])
  })
}

// The height left over a phone's keyboard, in a browser that makes the window lower for it (Android's does; an iPhone's lays the keyboard over the page, which no test here shows).
for (const { name, height } of [{ name: 'on a phone', height: 844 }, { name: 'on a phone whose keyboard is up', height: 480 }]) {
  test(`the confirmation leaves the request’s title in view behind it, ${name}`, async ({ page, request }) => {
    await page.addInitScript(() => window.localStorage.setItem('agency.inbox.confirmBefore', 'on'))
    await page.setViewportSize({ width: 390, height })
    await page.goto(PROPOSAL_AT)
    // By its class: what lies behind the confirmation has no role while it is open.
    const title = page.locator('.request-head h2')
    await expect(title).toHaveText(PROPOSAL)
    await toTheEnd(page)
    const box = await openDecide(page)
    await box.locator('label.inbox-option').filter({ hasText: 'Approve' }).click()
    await box.getByRole('textbox', { name: /^Comment/ }).fill('Start next week.')
    await box.getByRole('button', { name: 'Decide with “Approve”' }).click()
    const confirmation = page.getByRole('alertdialog')
    await expect(confirmation).toBeVisible()
    // Nothing is written there, so the keyboard goes: the focus is on a button.
    await expect(confirmation.getByRole('button', { name: 'Decide' })).toBeFocused()
    const [head, dialog] = [await title.boundingBox(), await confirmation.boundingBox()]
    expect(head?.y).toBeGreaterThanOrEqual(0)
    expect((head?.y ?? 0) + (head?.height ?? 0)).toBeLessThanOrEqual(dialog?.y ?? 0)
    await confirmation.getByRole('button', { name: 'Decide' }).click()
    await decisionsTaken(page, request)
  })
}

for (const { width, height } of [{ width: 1280, height: 800 }, { width: 390, height: 844 }]) {
  test(`a title the head cuts is read whole over the text without a press, ${width} wide`, async ({ page }) => {
    expect(LONG).toHaveLength(200)
    await withTitle(page, LONG)
    await page.setViewportSize({ width, height })
    await page.goto(PROPOSAL_AT)
    await expect(wholeTitle(page)).toHaveText(LONG)
    expect(await isDrawnWhole(page)).toBe(true)
    await expect(page.getByRole('heading', { level: 2, name: LONG })).toHaveCount(1)
  })

  test(`a title that fits stands in the head alone, ${width} wide`, async ({ page }) => {
    await page.setViewportSize({ width, height })
    await page.goto(PROPOSAL_AT)
    await expect(page.getByRole('heading', { level: 2, name: PROPOSAL })).toBeVisible()
    await expect(page.getByRole('article').getByText(PROPOSAL, { exact: true })).toHaveCount(1)
    await expect(wholeTitle(page)).toHaveCount(0)
  })
}

test('the whole title comes over the text as the window is made narrower or the letters larger, and goes when the head has room again', async ({ page }) => {
  await withTitle(page, MIDDLING)
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto(PROPOSAL_AT)
  await expect(page.getByRole('heading', { level: 2, name: MIDDLING })).toBeVisible()
  await expect(wholeTitle(page)).toHaveCount(0)
  await page.setViewportSize({ width: 760, height: 800 })
  await expect(wholeTitle(page)).toHaveText(MIDDLING)
  expect(await isDrawnWhole(page)).toBe(true)
  await page.setViewportSize({ width: 1280, height: 800 })
  await expect(wholeTitle(page)).toHaveCount(0)
  // Letters of twice the size, as a person sets them who reads badly.
  await page.evaluate(() => {
    document.documentElement.style.setProperty('--text-title', '32px')
    document.documentElement.style.setProperty('--text-read', '30px')
  })
  await expect(wholeTitle(page)).toHaveText(MIDDLING)
  expect(await isDrawnWhole(page)).toBe(true)
})
