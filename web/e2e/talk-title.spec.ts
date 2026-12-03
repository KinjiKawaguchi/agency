import { expect, test } from '@playwright/test'
import { resetNode, trackErrors } from './helpers'

// The title of the Talk page in Japanese is 13 characters wide: at a phone's width it must not leave one character alone on its second line, which only a browser's own line breaking shows.

let errors: () => string[]
test.beforeEach(({ page }) => {
  errors = trackErrors(page)
})
test.afterEach(() => {
  expect(errors()).toEqual([])
})

/** How many characters each line of the heading holds, top to bottom. */
const charactersPerLine = (heading: Element): number[] => {
  const text = heading.firstChild as Text
  const lines: Array<{ top: number; count: number }> = []
  for (let at = 0; at < text.length; at += 1) {
    const range = document.createRange()
    range.setStart(text, at)
    range.setEnd(text, at + 1)
    const top = Math.round(range.getBoundingClientRect().top)
    const last = lines[lines.length - 1]
    if (last !== undefined && Math.abs(last.top - top) < 4) last.count += 1
    else lines.push({ top, count: 1 })
  }
  return lines.map((line) => line.count)
}

for (const width of [320, 360, 390, 430]) {
  test(`does not leave one character alone on the last line of the Japanese title at ${width} px`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', conversations: true })
    await page.setViewportSize({ width, height: 800 })
    await page.goto('/talk?lang=ja')
    const heading = page.getByRole('heading', { level: 1, name: '話しかけられるエージェント' })
    await expect(heading).toBeVisible()
    const lines = await heading.evaluate(charactersPerLine)
    expect(lines.reduce((sum, count) => sum + count, 0)).toBe(13)
    // One line when it fits; else the break is between the two phrases, 話しかけられる and エージェント, and not inside the verb.
    expect([[13], [7, 6]], `the lines hold ${lines.join(' + ')} characters`).toContainEqual(lines)
  })
}
