import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, openDecide, PROPOSAL_AT, resetNode, trackErrors } from './helpers'

// A tab has one account after another: what the first one wrote, chose and was told is not there for the next one, and is there again for the first one.

const WORDS = 'Not before the audit is over.'

let errors: () => string[]
test.beforeEach(async ({ page, request }) => {
  errors = trackErrors(page)
  await page.clock.install()
  await resetNode(request, { conversations: true })
  await enrolBrowser(page, request)
})
test.afterEach(() => { expect(errors()).toEqual([]) })

/** The node says that this account is signed in now. */
async function signInAs(page: Page, account: string): Promise<void> {
  await page.unroute('**/api/me')
  await page.route('**/api/me', async (route) => {
    const response = await route.fetch()
    const me = await response.json() as { account: object }
    await route.fulfill({ response, json: { ...me, account: { ...me.account, id: account } } })
  })
}

const WAYS = {
  'without a reload': async (page: Page) => {
    // The page reads who is signed in every half a minute.
    const read = page.waitForResponse('**/api/me')
    await page.clock.fastForward(31_000)
    await read
  },
  'with a reload': async (page: Page) => void (await page.reload()),
}

for (const [way, comesBy] of Object.entries(WAYS)) {
  test(`a comment and a choice on a request stay with their account, ${way}`, async ({ page }) => {
    await page.goto(PROPOSAL_AT)
    const reject = async () => (await openDecide(page)).getByRole('checkbox', { name: /Reject/ })
    const field = page.locator('.inbox-decide-menu').getByRole('textbox', { name: /^Comment/ })
    await (await openDecide(page)).locator('label.inbox-option').filter({ hasText: 'Reject' }).click()
    await field.fill(WORDS)

    await signInAs(page, 'bob')
    await comesBy(page)
    await expect(page.locator('.inbox-decide-menu')).toBeHidden()
    await expect(await reject()).not.toBeChecked()
    await expect(page.getByText(WORDS)).toHaveCount(0)

    await signInAs(page, 'alice')
    await comesBy(page)
    await expect(page.locator('.inbox-decide-menu')).toBeHidden()
    await expect(await reject()).toBeChecked()
    await expect(field).toHaveValue(WORDS)
  })

  test(`the words in a chat stay with their account, ${way}`, async ({ page }) => {
    await page.goto('/talk/acme/app/lead')
    const field = page.getByRole('textbox', { name: 'Message to Lead' })
    await field.fill(WORDS)

    await signInAs(page, 'bob')
    await comesBy(page)
    await expect(field).toHaveValue('')

    await signInAs(page, 'alice')
    await comesBy(page)
    await expect(field).toHaveValue(WORDS)
  })
}
