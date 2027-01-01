import { expect, test, type APIRequestContext, type Locator, type Page } from '@playwright/test'
import { enrolBrowser, resetNode } from './helpers'

// The two dialogs, the common one (shared/ui/alert-dialog.tsx) and the plain one for what must stay light (shared/ui/plain-dialog.tsx), are drawn by different means. What a browser makes of
// them is compared here, on a page that opens both: the question before a plugin is taken away, and the form that adds one.

async function openPage(page: Page, request: APIRequestContext, theme: 'light' | 'dark' = 'light') {
  await resetNode(request, { chart: 'goals', outcomes: true, plugins: 'sample', unitPanels: 'sample', kpiSources: true })
  await enrolBrowser(page, request)
  // Plugins that are on and need no setting typed are those that can be added here. There are enough of them to be longer than a low window.
  await page.route('**/api/plugins', (route) => route.fulfill({ json: { plugins: ['Errors', 'Releases', 'Reviews', 'Downloads'].map((label) => (
    { id: label.toLowerCase(), label, reads: `Reads how many ${label.toLowerCase()} there were in the last week.`, provider: 'node', isOn: true, keys: [], settings: [], rules: [], outputs: [], attachedTo: [] }
  )) } }))
  await page.goto(`/org/acme/app?tab=goal&theme=${theme}`)
}

const adder = (page: Page) => page.getByRole('region', { name: 'Plugins' }).getByRole('button', { name: 'Add a plugin' })

type Time = '60s' | ''

/** Presses a button that opens a dialog, and stretches the time the dialog takes to come, or leaves it its own. With the key, as a pointer waits until all around the button stands still. */
async function press(page: Page, button: Locator, time: Time) {
  await button.focus()
  await page.evaluate((value) => document.documentElement.style.setProperty('--time-change', value), time)
  await page.keyboard.press('Enter')
}

async function openPlain(page: Page, time: Time = ''): Promise<Locator> {
  await press(page, adder(page), time)
  const dialog = page.getByRole('dialog', { name: 'Add a plugin' })
  await expect(dialog).toBeVisible()
  return dialog
}

async function openCommon(page: Page, time: Time = ''): Promise<Locator> {
  await press(page, page.getByRole('button', { name: 'Settings of Uptime' }).first(), '')
  await press(page, page.getByRole('dialog', { name: 'Settings of Uptime' }).getByRole('button', { name: 'Remove from the unit' }), time)
  const dialog = page.getByRole('alertdialog')
  await expect(dialog).toBeVisible()
  return dialog
}

const BOX = ['border-top-left-radius', 'border-top-width', 'background-color', 'color', 'box-shadow', 'padding-top', 'padding-left', 'row-gap', 'max-height', 'overflow-y']
const HEADING = ['font-size', 'font-weight', 'line-height', 'color', 'margin-top', 'margin-bottom']

/** What is drawn of an open dialog: its box, its heading, where it stands, and the shade behind it. */
const drawn = (dialog: Locator) => dialog.evaluate((element, [box, heading]) => {
  const read = (style: CSSStyleDeclaration, names: string[]) => Object.fromEntries(names.map((name) => [name, style.getPropertyValue(name)]))
  const overlay = document.querySelector('[data-slot="alert-dialog-overlay"]')
  const shade = element instanceof HTMLDialogElement ? getComputedStyle(element, '::backdrop') : getComputedStyle(overlay!)
  const { left, top, width, height } = element.getBoundingClientRect()
  // The phone keeps room for a scrollbar at its side, which this width is without.
  const room = document.documentElement.getBoundingClientRect().width
  return {
    box: read(getComputedStyle(element), box!),
    heading: read(getComputedStyle(element.querySelector('h2')!), heading!),
    shade: read(shade, ['background-color']),
    width,
    room,
    isInTheMiddle: [Math.abs(left + width / 2 - room / 2) <= 1, Math.abs(top + height / 2 - innerHeight / 2) <= 1],
  }
}, [BOX, HEADING])

/** How an opening dialog and the shade behind it move. Time is stretched by then, so that a slow machine still finds them on their way. */
const movements = (dialog: Locator) => dialog.evaluate((element) => {
  const overlay = document.querySelector('[data-slot="alert-dialog-overlay"]')
  return document.getAnimations().flatMap((one) => {
    if (!(one instanceof CSSTransition) || !(one.effect instanceof KeyframeEffect)) return []
    const { target, pseudoElement } = one.effect
    const part = target === element ? (pseudoElement === null ? 'box' : 'shade') : target === overlay ? 'shade' : undefined
    // With reduced motion each is over at once (theme/base.css), which is no movement.
    if (part === undefined || Number(one.effect.getTiming().duration) < 1) return []
    const [from, to] = one.effect.getKeyframes()
    const property = one.transitionProperty
    return [`${part}: ${property} ${String(from![property])} to ${String(to![property])} in ${String(one.effect.getTiming().duration)} ms, ${String(one.effect.getTiming().easing)}`]
  }).sort()
})

for (const theme of ['light', 'dark'] as const) {
  test(`the plain dialog is drawn as the common one is in ${theme}`, async ({ page, request }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' })
    await openPage(page, request, theme)
    const plain = await drawn(await openPlain(page))
    await page.keyboard.press('Escape')
    const common = await drawn(await openCommon(page))
    expect(common.box['box-shadow']).not.toBe('none')
    expect(common.isInTheMiddle).toEqual([true, true])
    expect(plain).toEqual(common)
  })
}

test('on a phone the plain dialog stands in the middle too, and takes the width there is', async ({ page, request }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.setViewportSize({ width: 390, height: 844 })
  await openPage(page, request)
  const plain = await drawn(await openPlain(page))
  await page.keyboard.press('Escape')
  const common = await drawn(await openCommon(page))
  expect(plain.width).toBe(plain.room - 32)
  expect({ ...plain, width: common.width }).toEqual(common)
})

for (const reducedMotion of ['no-preference', 'reduce'] as const) {
  test(`the plain dialog comes as the common one does, with the motion setting "${reducedMotion}"`, async ({ page, request }) => {
    await page.emulateMedia({ reducedMotion })
    await openPage(page, request)
    const plain = await movements(await openPlain(page, '60s'))
    await page.keyboard.press('Escape')
    // The common one moves from its second opening on: the first draws it open at once, as its file has only come then.
    const first = await openCommon(page)
    await page.keyboard.press('Escape')
    await expect(first).toHaveCount(0)
    const again = await openCommon(page, '60s')
    await expect(again).not.toHaveAttribute('data-starting-style')
    const common = await movements(again)
    expect(plain).toEqual(common)
    expect(common.some((one) => one.includes('scale'))).toBe(reducedMotion === 'no-preference')
  })
}

test('Escape closes the plain dialog and a press beside it does not, and nothing behind it can be reached', async ({ page, request }) => {
  await openPage(page, request)
  const dialog = await openPlain(page)
  await page.mouse.click(5, 5)
  await expect(dialog).toBeVisible()
  // The focus goes round in the dialog, and out of it only to the browser itself.
  for (let press = 0; press < 12; press += 1) {
    await page.keyboard.press('Tab')
    expect(await dialog.evaluate((element) => document.activeElement === document.body || element.contains(document.activeElement))).toBe(true)
  }
  // What is behind it takes no focus either, which is how a browser also keeps it from a screen reader.
  expect(await adder(page).evaluate((button: HTMLElement) => {
    button.focus()
    return document.activeElement === button
  })).toBe(false)
  await page.keyboard.press('Escape')
  await expect(dialog).toHaveCount(0)
  await expect(adder(page)).toBeFocused()
})

test('with the keyboard of a phone open the plain dialog scrolls inside, and its last button can be pressed', async ({ page, request }) => {
  await page.setViewportSize({ width: 390, height: 400 })
  await openPage(page, request)
  const dialog = await openPlain(page)
  const box = (await dialog.boundingBox())!
  expect(box.y).toBeGreaterThanOrEqual(16)
  expect(box.y + box.height).toBeLessThanOrEqual(384)
  expect(await dialog.evaluate((element) => element.scrollHeight > element.clientHeight && element.scrollWidth === element.clientWidth)).toBe(true)
  const cancel = dialog.getByRole('button', { name: 'Cancel' })
  await cancel.scrollIntoViewIfNeeded()
  await expect(cancel).toBeInViewport({ ratio: 1 })
  await cancel.click()
  await expect(dialog).toHaveCount(0)
})
