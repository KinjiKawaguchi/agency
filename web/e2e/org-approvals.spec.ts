import { expect, test, type Page } from '@playwright/test'
import { pageScrollsSideways, resetNode, stickingOut, trackErrors } from './helpers'

const executablePath = process.env.AGENCY_CHROMIUM_PATH
// The claims are answered by this test, which the worker would not let through (pwa.spec.ts has the worker's own).
test.use({ ...(executablePath === undefined ? {} : { launchOptions: { executablePath } }), serviceWorkers: 'block' })

const waiting = (seat: string, seatLabel: string, pairingCode: string) => ({ id: `acme.${seat}`, org: 'acme', seat, seatLabel, deviceLabel: 'Firefox on Windows', pairingCode, redeemedAt: '2026-11-20T09:00:00Z' })

let errors: () => string[]

test.beforeEach(({ page }) => {
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

/** Two people wait. What is sent for them is written down, and takes them off the list. */
async function twoWait(page: Page): Promise<string[]> {
  let claims = [waiting('dan', 'Dan (finance)', '3f2a-9c01-77be'), waiting('eve', 'Eve (sales)', '8d14-02c7-5ab9')]
  const sent: string[] = []
  await page.route('**/api/claims', (route) => route.fulfill({ json: { claims } }))
  await page.route('**/api/claims/*/*', (route) => {
    const [, id, answer] = /claims\/([^/]+)\/(\w+)$/.exec(new URL(route.request().url()).pathname) ?? []
    sent.push(`${answer} ${id}`)
    const seat = claims.find((claim) => claim.id === id)?.seat
    claims = claims.filter((claim) => claim.id !== id)
    return answer === 'confirm' ? route.fulfill({ json: { org: 'acme', seat, version: 2 } }) : route.fulfill({ status: 204 })
  })
  return sent
}

for (const { name, hasTouch, ...viewport } of [
  { name: 'with a mouse', width: 1280, height: 900, hasTouch: false },
  { name: 'with a finger', width: 390, height: 844, hasTouch: true },
]) {
  test.describe(name, () => {
    test.use({ viewport, hasTouch })

    test('a second press in the place of an answer lets nobody else in, and moves no card', async ({ page, request }) => {
      await resetNode(request, { members: true, claims: 'waiting' })
      const sent = await twoWait(page)
      await page.goto('/org?page=approvals')
      const [dan, eve] = [page.getByRole('listitem', { name: 'Dan (finance)' }), page.getByRole('listitem', { name: 'Eve (sales)' })]
      // Measure in page coordinates after the entrance translation has finished.
      await eve.evaluate(async (card) => {
        await Promise.all(card.closest('.open-page')!.getAnimations().map((animation) => animation.finished))
      })
      const before = await eve.boundingBox()
      const button = await dan.getByRole('button', { name: 'Approve' }).boundingBox()
      if (before === null || button === null) throw new Error('the cards are not there')
      const [x, y] = [button.x + button.width / 2, button.y + button.height / 2]
      const press = () => (hasTouch ? page.touchscreen.tap(x, y) : page.mouse.click(x, y))
      await press()
      await expect(dan.getByRole('status')).toHaveText('Approved')
      await press()
      await press()
      expect(await eve.boundingBox()).toEqual(before)
      expect(sent).toEqual(['confirm acme.dan'])
      await expect(eve.getByRole('button', { name: 'Approve' })).toBeEnabled()
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])

      await eve.getByRole('button', { name: 'Refuse' }).click()
      await expect(page).toHaveURL(/page=members/)
      await expect(page.getByRole('searchbox')).toBeVisible()
      expect(sent).toEqual(['confirm acme.dan', 'reject acme.eve'])
    })
  })
}
