import { expect, test, type Page } from '@playwright/test'
import { resetNode, trackErrors } from './helpers'

// Japanese text breaks between its phrases, on every screen, from one rule on the page's language (theme/base.css). Which line a browser puts a character on is only
// seen in a browser, so each phrase that a line broke in the past is checked to be on one line, at the width of a phone.

let errors: () => string[]
test.beforeEach(({ page }) => {
  errors = trackErrors(page)
})
test.afterEach(() => {
  expect(errors()).toEqual([])
})

const WIDTH = 390
const SCREENS = [
  { name: 'the talk list', path: '/talk?lang=ja', ready: 'エージェント' },
  { name: 'the inbox', path: '/desk?lang=ja', ready: 'インボックス' },
  { name: 'the org screen', path: '/org?lang=ja', ready: '組織' },
] as const

/** The phrases of the device notice, which every screen has until the browser is added, and of the list of agents. */
const PHRASES = ['決めたり', 'コメントしたり', 'このブラウザ', '追加されて', 'エージェント', '読めませんでした']

/** The tops of the lines that the characters of `phrase` are on, in the first element that holds it: more than one means the phrase was broken. */
async function linesOf(page: Page, phrase: string): Promise<number[] | undefined> {
  return page.evaluate((wanted) => {
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
      const at = (node.textContent ?? '').indexOf(wanted)
      if (at < 0 || (node.parentElement?.closest('script, style, [hidden], .sr-only') ?? null) !== null) continue
      const tops = new Set<number>()
      for (let index = at; index < at + wanted.length; index += 1) {
        const range = document.createRange()
        range.setStart(node, index)
        range.setEnd(node, index + 1)
        const box = range.getBoundingClientRect()
        if (box.width > 0) tops.add(Math.round(box.top / 4))
      }
      return [...tops]
    }
    return undefined
  }, phrase)
}

for (const screen of SCREENS) {
  test(`keeps each phrase on one line on ${screen.name} at ${WIDTH} px`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', conversations: true })
    await page.setViewportSize({ width: WIDTH, height: 900 })
    await page.goto(screen.path)
    await expect(page.getByText(screen.ready).first()).toBeVisible()
    await page.waitForTimeout(300)
    let checked = 0
    for (const phrase of PHRASES) {
      const tops = await linesOf(page, phrase)
      if (tops === undefined) continue
      checked += 1
      expect(tops, `「${phrase}」 is on ${tops.length} lines on ${screen.name}`).toHaveLength(1)
    }
    // The device notice is on every screen of a browser that is not added: at least its phrases were looked at.
    expect(checked).toBeGreaterThanOrEqual(3)
  })
}

test('breaks Japanese by phrase and its headings in lines of a like length, and leaves code, fields and tables to the browser', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true })
  await page.setViewportSize({ width: WIDTH, height: 900 })
  await page.goto('/talk?lang=ja')
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
  const styles = await page.evaluate(() => {
    const made = (tag: string): Element => document.body.appendChild(document.createElement(tag))
    const of = (element: Element) => {
      const style = getComputedStyle(element)
      return { wordBreak: style.wordBreak, textWrap: style.textWrapStyle }
    }
    return {
      body: of(document.body),
      paragraph: of(made('p')),
      heading: of(document.querySelector('h1') as Element),
      code: of(made('code')),
      pre: of(made('pre')),
      field: of(made('textarea')),
      table: of(made('table')),
    }
  })
  expect(styles.body.wordBreak).toBe('auto-phrase')
  expect(styles.paragraph.wordBreak).toBe('auto-phrase')
  expect(styles.heading).toEqual({ wordBreak: 'auto-phrase', textWrap: 'balance' })
  for (const kept of [styles.code, styles.pre, styles.field, styles.table]) expect(kept.wordBreak).toBe('normal')
})

test('leaves English as it is', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true })
  await page.setViewportSize({ width: WIDTH, height: 900 })
  await page.goto('/talk?lang=en')
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
  const style = await page.evaluate(() => ({ body: getComputedStyle(document.body).wordBreak, heading: getComputedStyle(document.querySelector('h1') as Element).textWrapStyle }))
  expect(style.body).toBe('normal')
  expect(style.heading).not.toBe('balance')
})

test('keeps the cells of a table and what is nested in code to the browser’s breaking, not only the table and the code themselves', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true })
  await page.goto('/talk?lang=ja')
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
  const kept = await page.evaluate(() => {
    const sample = document.createElement('div')
    sample.innerHTML = '<table><tbody><tr><th>名前</th><td><span>エージェント</span></td></tr></tbody></table><pre><code><span>コメントしたり</span></code></pre><p><span>決めたり</span></p>'
    document.body.appendChild(sample)
    const wordBreak = (selector: string): string[] => [...sample.querySelectorAll(selector)].map((element) => getComputedStyle(element).wordBreak)
    return { inside: wordBreak('th, td, td span, code span'), prose: wordBreak('p, p span') }
  })
  expect(kept.inside).toEqual(['normal', 'normal', 'normal', 'normal'])
  expect(kept.prose).toEqual(['auto-phrase', 'auto-phrase'])
})
