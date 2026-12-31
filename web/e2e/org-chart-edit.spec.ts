import { expect, test, type Locator } from '@playwright/test'
import { pageScrollsSideways, resetNode, trackErrors } from './helpers'

async function expectTarget(button: Locator) {
  await expect(button).toBeInViewport()
  await expect.poll(() => button.evaluate((element) => {
    const rect = element.getBoundingClientRect()
    return element.contains(document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2))
  })).toBe(true)
}

for (const width of [1280, 390]) {
  test(`edit the chart by keyboard or drag and leave a draft at ${width}px`, async ({ page, request }) => {
    const errors = trackErrors(page)
    await page.setViewportSize({ width, height: 900 })
    await resetNode(request, { chart: 'sample' })
    const requests: string[] = []
    page.on('request', (req) => {
      if (new URL(req.url()).pathname.includes('/draft')) requests.push(req.method())
    })
    await page.goto('/org?lang=en')
    const button = (name: string) => page.getByRole('button', { name, exact: true })
    await expect(button('Change the organization')).toBeVisible()
    expect(requests).toEqual([])
    await button('Change the organization').click()
    const grip = button('Move App lead')
    await grip.click()
    await page.getByRole('dialog').getByText('Studio', { exact: true }).click()
    await expect(page.getByText('1 change', { exact: true })).toBeVisible()
    await button('Bring App lead back').click()
    await button('Move App').focus()
    await page.keyboard.press('Enter')
    await page.getByRole('dialog').getByText('Studio', { exact: true }).click()
    await button('Bring App back').click()
    // Keep both endpoints in the viewport before pressing down. Scrolling between down and the first move moves the grip away.
    await button('Studio').evaluate((element) => element.scrollIntoView({ block: 'center' }))
    await expectTarget(grip)
    await expectTarget(button('Studio'))
    await grip.dragTo(button('Studio'))
    await expect(button('Bring App lead back')).toBeVisible()
    await button('Add to Development').click()
    await button('Subteam').click()
    await page.getByLabel('Team name').fill('Mobile')
    await button('Add').click()
    await expect(button('Add to Mobile')).toBeVisible()
    await expectTarget(button('Check'))
    await button('App').evaluate((element) => element.scrollIntoView({ block: 'center' }))
    await expectTarget(button('Move Development lead'))
    await expectTarget(button('App'))
    expect(await pageScrollsSideways(page)).toBe(false)
    await button('Finish editing').click()
    await expect(button('Change the organization')).toBeVisible()
    await expect(grip).toBeHidden()
    await expect(page.getByText('2 changes', { exact: true })).toBeVisible()
    expect(requests).toEqual(['GET'])
    expect(errors()).toEqual([])
  })
}
