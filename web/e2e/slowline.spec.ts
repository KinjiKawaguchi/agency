import { appendFileSync } from 'node:fs'
import { expect, test, type Browser, type CDPSession, type Page } from '@playwright/test'
import { resetNode } from './helpers'

// Where the time goes until the first request of the desk is in the document, in the setup of load.spec.ts (the processor 4 times slower).
// One line of JSON a load, to the file that TIMELINE_OUT names. It judges nothing.
const RUNS = 5

interface Seen {
  desk: number
  marks: Array<[string, number]>
  long: Array<[number, number]>
}

async function watch(page: Page): Promise<CDPSession> {
  await page.addInitScript(() => {
    const seen: Seen = { desk: -1, marks: [], long: [] }
    ;(window as unknown as { __seen: Seen }).__seen = seen
    new PerformanceObserver((list) => seen.long.push(...list.getEntries().map((one): [number, number] => [Math.round(one.startTime), Math.round(one.duration)]))).observe({ type: 'longtask', buffered: true })
    const first = new Set<string>()
    const note = (name: string, selector: string): void => {
      if (first.has(name) || document.querySelector(selector) === null) return
      first.add(name)
      seen.marks.push([name, Math.round(performance.now())])
    }
    const observer = new MutationObserver(() => {
      note('shell', 'nav')
      note('desk frame', '.desk')
      note('icons', 'svg.icon-sprite')
      if (document.querySelector('[role="option"]') !== null) {
        seen.desk = performance.now()
        observer.disconnect()
      }
    })
    observer.observe(document, { childList: true, subtree: true })
  })
  const session = await page.context().newCDPSession(page)
  await session.send('Emulation.setCPUThrottlingRate', { rate: Number(process.env.TIMELINE_RATE ?? 4) })
  await session.send('Performance.enable')
  return session
}

/** What the page says went wrong, from its first request on. */
function heard(page: Page): string[] {
  const told: string[] = []
  page.on('pageerror', (error) => told.push(`page error: ${error.message}`))
  page.on('requestfailed', (one) => told.push(`request failed: ${new URL(one.url()).pathname} ${one.failure()?.errorText}`))
  page.on('response', (one) => void (one.status() >= 400 && told.push(`${one.status()}: ${new URL(one.url()).pathname}`)))
  page.on('console', (one) => void (['error', 'warning'].includes(one.type()) && told.push(`console ${one.type()}: ${one.text()}`)))
  return told
}

async function read(page: Page, session: CDPSession, kind: string): Promise<void> {
  const told = heard(page)
  try {
    await seen(page, session, kind)
  } catch (error) {
    // A load that never shows a request is written down with what the page shows, and the others go on.
    const shown = await page.evaluate(() => ({ now: Math.round(performance.now()), text: document.body.innerText.slice(0, 1500), files: performance.getEntriesByType('resource').length })).catch((reason: unknown) => String(reason))
    appendFileSync(process.env.TIMELINE_HUNG ?? 'hung.jsonl', `${JSON.stringify({ tree: process.env.TIMELINE_TREE, kind, at: new Date().toISOString(), error: String(error).slice(0, 600), told, shown })}\n`)
  }
}

async function seen(page: Page, session: CDPSession, kind: string): Promise<void> {
  await page.goto('/desk', { waitUntil: 'commit' })
  await page.waitForFunction(() => (window as unknown as { __seen?: Seen }).__seen !== undefined && (window as unknown as { __seen: Seen }).__seen.desk > 0, undefined, { timeout: 20_000 })
  const { metrics } = await session.send('Performance.getMetrics')
  const told = await page.evaluate(() => {
    const seen = (window as unknown as { __seen: Seen }).__seen
    return {
      desk: Math.round(seen.desk),
      paint: Math.round(performance.getEntriesByName('first-contentful-paint')[0]?.startTime ?? -1),
      marks: seen.marks,
      long: seen.long.filter(([start]) => start < seen.desk),
      files: performance
        .getEntriesByType('resource')
        .filter((one) => one.startTime < seen.desk)
        .map((one) => [new URL(one.name).pathname.replace('/assets/', ''), Math.round(one.startTime), Math.round((one as PerformanceResourceTiming).responseEnd), (one as PerformanceResourceTiming).decodedBodySize]),
    }
  })
  const work = Object.fromEntries(metrics.filter(({ name }) => ['ScriptDuration', 'LayoutDuration', 'RecalcStyleDuration', 'TaskDuration', 'LayoutCount', 'RecalcStyleCount', 'Nodes'].includes(name)).map(({ name, value }) => [name, Math.round(name.endsWith('Duration') ? value * 1000 : value)]))
  appendFileSync(process.env.TIMELINE_OUT ?? 'timeline.jsonl', `${JSON.stringify({ tree: process.env.TIMELINE_TREE, kind, ...told, work })}\n`)
}

async function cold(browser: Browser): Promise<void> {
  for (let run = 0; run < RUNS; run++) {
    const context = await browser.newContext({ baseURL: test.info().project.use.baseURL })
    const page = await context.newPage()
    await read(page, await watch(page), 'cold')
    await context.close()
  }
}

async function warm(browser: Browser): Promise<void> {
  const context = await browser.newContext({ baseURL: test.info().project.use.baseURL })
  const first = await context.newPage()
  await first.goto('/desk')
  expect(await first.evaluate(() => navigator.serviceWorker.ready.then(() => true))).toBe(true)
  await first.goto('/desk')
  await first.close()
  // A page of its own for each load: the numbers of the session are counted from the page's start.
  for (let run = 0; run < RUNS; run++) {
    const page = await context.newPage()
    await read(page, await watch(page), 'warm')
    await page.close()
  }
  await context.close()
}

test('tells where the time to the first request goes', async ({ browser, request }) => {
  test.setTimeout(270_000)
  await resetNode(request)
  await cold(browser)
  await warm(browser)
})
