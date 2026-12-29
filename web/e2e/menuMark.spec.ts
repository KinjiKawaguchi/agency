import { expect, test, type Page } from '@playwright/test'
import { resetNode } from './helpers'

// The mark behind the open row of the menu is read from the page's layout, so it is drawn a moment after the row itself. Each painted frame is looked at here: none may show the open row with
// its mark missing or somewhere else.
interface Seen {
  frames: number
  misses: string[]
}

async function watchTheMark(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const seen: Seen = { frames: 0, misses: [] }
    ;(window as unknown as { __mark: Seen }).__mark = seen
    const ends = (one: Element): number[] => {
      const { top, left, right } = one.getBoundingClientRect()
      return [top, left, right]
    }
    const look = (): void => {
      const menu = document.querySelector('[data-slot=sidebar-menu]')
      // The rows under an entry are not shown while the menu is folded: the mark stands at the entry then.
      const isFolded = menu?.closest('[data-slot=sidebar]')?.getAttribute('data-state') === 'collapsed'
      const row = isFolded ? null : menu?.querySelector('[data-slot=sidebar-menu-sub-button][data-active]')
      const open = row ?? menu?.querySelector('[data-slot=sidebar-menu-button][data-active]')
      if (open === null || open === undefined) return
      const mark = menu?.querySelector('[data-slot=sidebar-menu-mark]')
      // It slides from one row to another, and where it ends is looked at. On its way it is to be seen: a slide from a place of another shape of the menu starts with no width at all.
      if (mark !== null && mark !== undefined && mark.getAnimations().length > 0) {
        const { width } = mark.getBoundingClientRect()
        if (width < 10) seen.misses.push(`${Math.round(performance.now())} ms: the mark slides with a width of ${width}`)
        return
      }
      seen.frames += 1
      const at = mark === null || mark === undefined ? undefined : ends(mark)
      if (at === undefined || ends(open).some((end, index) => Math.abs(end - (at[index] ?? Infinity)) > 1)) seen.misses.push(`${Math.round(performance.now())} ms: the row at ${ends(open).join(', ')}, the mark at ${at?.join(', ') ?? 'no place'}`)
    }
    // A task that a frame's own callback asks for runs once that frame was painted. This priority puts it in front of the work that React has waiting, which would draw what no frame has shown yet.
    const { scheduler } = window as unknown as { scheduler: { postTask: (work: () => void, how: { priority: 'user-blocking' }) => Promise<void> } }
    const each = (): void => {
      void scheduler.postTask(look, { priority: 'user-blocking' })
      requestAnimationFrame(each)
    }
    requestAnimationFrame(each)
  })
}

const seenBy = (page: Page): Promise<Seen> => page.evaluate(() => (window as unknown as { __mark: Seen }).__mark)

async function settled(page: Page): Promise<void> {
  await expect(page.getByRole('option').first()).toBeVisible()
  await page.waitForTimeout(500)
}

for (const reducedMotion of ['no-preference', 'reduce'] as const) {
  test(`the mark stands behind the open row in every frame of a load, of a reload with a request open, and after the window changes its width (motion: ${reducedMotion})`, async ({ page, request }) => {
    await page.emulateMedia({ reducedMotion })
    await resetNode(request)
    await watchTheMark(page)
    await page.goto('/desk')
    await settled(page)
    const first = await seenBy(page)
    expect(first.frames).toBeGreaterThan(5)
    expect(first.misses).toEqual([])

    await page.getByRole('option').nth(1).click()
    await expect(page.getByRole('option').nth(1)).toHaveAttribute('aria-selected', 'true')
    await page.reload()
    await settled(page)
    await expect(page.getByRole('option').nth(1)).toHaveAttribute('aria-selected', 'true')
    expect((await seenBy(page)).misses).toEqual([])

    for (const width of [900, 600, 1280]) {
      await page.setViewportSize({ width, height: 700 })
      await page.waitForTimeout(500)
      expect((await seenBy(page)).misses, `at ${width} px`).toEqual([])
    }
  })
}

test('the mark is at its place at once when the window goes straight from a wide one to a phone’s and back, as the side menu turns into a bar', async ({ page, request }) => {
  await resetNode(request, { members: true })
  // On this page the mark of the side menu stands at a row under the entry, which a phone's bar does not have.
  await page.goto('/org?page=members')
  await expect(page.locator('[data-slot=sidebar-menu-sub-button][data-active]')).toBeVisible()
  await page.evaluate(() => {
    const slides: string[] = []
    ;(window as unknown as { __slides: string[] }).__slides = slides
    document.addEventListener('transitionrun', (event) => {
      if (event.target instanceof Element && event.target.matches('[data-slot=sidebar-menu-mark]')) slides.push(event.propertyName)
    })
  })
  for (const width of [600, 1280]) {
    await page.setViewportSize({ width, height: 700 })
    await page.waitForTimeout(500)
    if (width === 600) expect(await page.evaluate(() => (window as unknown as { __slides: string[] }).__slides), `at ${width} px`).toEqual([])
    const [mark, entry] = await Promise.all([page.locator('[data-slot=sidebar-menu-mark]').boundingBox(), page.locator('[data-slot=sidebar-menu] [data-active]').last().boundingBox()])
    expect(mark?.x).toBeCloseTo(entry?.x ?? -1, 0)
  }
})
