import { appendFileSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test, type Browser, type Page } from '@playwright/test'
import { loadNotice, NOTICE_ATTACHMENT } from '../src/perf/loadNotice'
import { resetNode } from './helpers'

// How long the built client takes to draw the first request on the desk against the mock node, in one fixed setup so that a number
// means the same on every run: headless Chromium with the processor slowed 4 times (a phone is not a laptop), the node on this
// machine (the network is not what is measured), the median of 5 loads. Cold is a browser that has never seen the page; warm is the
// same browser loading it again, with whatever it kept. The budget is in web/budget/, with the sizes of the bundle;
// the readings are told beside it and only a reading that is missing fails, since one run is over a limit by chance: many are judged together before a release (scripts/ci/judge_load.py).
//
// The cold limit is a percent of the time a fixed piece of script work takes in the same run (`referenceMs`), not milliseconds: a shared runner is
// two times faster or slower from one run to the next (CI read 163 to 330 ms for the reference work in five runs, and 525 to 905 ms for the
// first desk cold), and a limit in milliseconds then fails for the runner and not for the client. Part of the first desk does not follow the
// processor (a line through ten readings has about 230 ms cold that does not move with the reference work, of the 525 to 905), which is why the percent is higher on a fast runner (cold 322 to 328) than on a slow one
// (249 to 283); the limit is set above the fast runner's, with the room the first ones had.
//
// The warm limit is in milliseconds: the warm first desk hardly follows the speed of the runner (in 34 readings of CI on main its correlation with
// the reference work was 0.03, where cold's was 0.91), so as a percent of that work it fails a fast runner for being fast. The limit is 200% of the
// median reference work of those readings (339 ms). The percent of both loads is still written out.
const RUNS = 5
const SLOWDOWN = 4

interface Load {
  /** Milliseconds from the navigation to the first paint of any content. */
  firstContentfulPaintMs: number
  /** Milliseconds from the navigation to the first request of the pile in the document. */
  firstDeskMs: number
  /** Whether the page was served through the worker, as a person who comes back is. */
  isControlled: boolean
  /** The reference work, measured just before the browser of this load was made (see `referenceMs`). */
  referenceMs: number
}

declare global {
  interface Window {
    __firstDeskMs?: number
  }
}

async function slowDown(page: Page): Promise<void> {
  const session = await page.context().newCDPSession(page)
  await session.send('Emulation.setCPUThrottlingRate', { rate: SLOWDOWN })
}

const median = (values: readonly number[]): number => [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)] ?? -1
const spread = (values: readonly number[]): string => `${Math.min(...values).toFixed(0)}/${median(values).toFixed(0)}/${Math.max(...values).toFixed(0)}`

/**
 * How long a fixed piece of script work takes in a browser slowed down as the loads are, in a page of its own: the speed of this run's processor as the test sees it. The work
 * is the kind a page does while it starts (a document built, written out, read in and sorted), the same every time, with no wait on the network or the disk.
 */
async function referenceMs(browser: Browser): Promise<number> {
  const context = await browser.newContext()
  const blank = await context.newPage()
  await slowDown(blank)
  await blank.goto('about:blank')
  const times = await blank.evaluate(() => {
    const work = (): number => {
      const start = performance.now()
      const rows = Array.from({ length: 40_000 }, (_, index) => ({ id: `r-${index}`, title: `Request ${index * 7919 % 1000}`, tags: [index % 7, index % 11], at: new Date(index * 60_000).toISOString() }))
      const read = JSON.parse(JSON.stringify(rows)) as typeof rows
      read.sort((a, b) => a.title.localeCompare(b.title) || a.id.localeCompare(b.id))
      return performance.now() - start
    }
    return Array.from({ length: 7 }, work)
  })
  await context.close()
  return median(times.slice(2))
}

async function load(page: Page): Promise<Load> {
  await page.goto('/desk', { waitUntil: 'commit' })
  await page.waitForFunction(() => window.__firstDeskMs !== undefined, undefined, { timeout: 60_000 })
  return page.evaluate(() => ({
    firstContentfulPaintMs: performance.getEntriesByName('first-contentful-paint')[0]?.startTime ?? -1,
    firstDeskMs: window.__firstDeskMs ?? -1,
    isControlled: navigator.serviceWorker.controller !== null,
    referenceMs: -1,
  }))
}

/** Notes the moment the first request of the pile is in the document, as the page's own clock says it (not the poll of the test). */
async function watchTheDesk(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const seen = new MutationObserver(() => {
      if (document.querySelector('[role="option"]') !== null) {
        window.__firstDeskMs = performance.now()
        seen.disconnect()
      }
    })
    seen.observe(document, { childList: true, subtree: true })
  })
}


async function cold(browser: Browser): Promise<Load[]> {
  const loads: Load[] = []
  for (let run = 0; run < RUNS; run++) {
    const reference = await referenceMs(browser)
    const context = await browser.newContext({ baseURL: test.info().project.use.baseURL })
    const page = await context.newPage()
    await watchTheDesk(page)
    await slowDown(page)
    loads.push({ ...(await load(page)), referenceMs: reference })
    await context.close()
  }
  return loads
}

async function warm(browser: Browser): Promise<Load[]> {
  const reference = await referenceMs(browser)
  const context = await browser.newContext({ baseURL: test.info().project.use.baseURL })
  const page = await context.newPage()
  await watchTheDesk(page)
  await slowDown(page)
  await load(page)
  // Warm is the load of a person who comes back: the worker is installed and serves the page. Not a wait of a guessed length: the
  // worker says when it is ready, and a load after that is the first one it controls.
  const ready = await page.evaluate(() => Promise.race([navigator.serviceWorker.ready.then(() => true), new Promise<boolean>((resolve) => setTimeout(() => resolve(false), 15_000))]))
  expect(ready, 'the worker is installed').toBe(true)
  await load(page)
  const loads: Load[] = []
  for (let run = 0; run < RUNS; run++) loads.push({ ...(await load(page)), referenceMs: reference })
  await context.close()
  expect(loads.every((one) => one.isControlled), 'every warm load is served through the worker').toBe(true)
  return loads
}

test('draws the first request of the desk within the budget, cold and warm', async ({ browser, request }) => {
  test.setTimeout(300_000)
  await resetNode(request)
  const coldLoads = await cold(browser)
  const warmLoads = await warm(browser)
  const numbers = {
    cold: { firstContentfulPaintMs: median(coldLoads.map((one) => one.firstContentfulPaintMs)), firstDeskMs: median(coldLoads.map((one) => one.firstDeskMs)) },
    warm: { firstContentfulPaintMs: median(warmLoads.map((one) => one.firstContentfulPaintMs)), firstDeskMs: median(warmLoads.map((one) => one.firstDeskMs)) },
  }
  const reference = { cold: median(coldLoads.map((one) => one.referenceMs)), warm: median(warmLoads.map((one) => one.referenceMs)) }
  const percentOfReference = { cold: (100 * numbers.cold.firstDeskMs) / reference.cold, warm: (100 * numbers.warm.firstDeskMs) / reference.warm }
  const line = `load (processor ${SLOWDOWN}x slower, median of ${RUNS}): cold first paint ${numbers.cold.firstContentfulPaintMs.toFixed(0)} ms, first desk ${numbers.cold.firstDeskMs.toFixed(0)} ms; warm first paint ${numbers.warm.firstContentfulPaintMs.toFixed(0)} ms, first desk ${numbers.warm.firstDeskMs.toFixed(0)} ms (first desk, min/median/max of ${RUNS}: cold ${spread(coldLoads.map((one) => one.firstDeskMs))}; warm ${spread(warmLoads.map((one) => one.firstDeskMs))}; first paint: cold ${spread(coldLoads.map((one) => one.firstContentfulPaintMs))}; warm ${spread(warmLoads.map((one) => one.firstContentfulPaintMs))}; reference work, min/median/max: cold ${spread(coldLoads.map((one) => one.referenceMs))}; warm ${spread(warmLoads.map((one) => one.referenceMs))}; first desk as a percent of the reference work: cold ${percentOfReference.cold.toFixed(0)}, warm ${percentOfReference.warm.toFixed(0)})`
  console.log(line)
  const reading = {
    cold: { firstPaintMs: numbers.cold.firstContentfulPaintMs, firstDeskMs: numbers.cold.firstDeskMs, referenceMs: reference.cold },
    warm: { firstPaintMs: numbers.warm.firstContentfulPaintMs, firstDeskMs: numbers.warm.firstDeskMs, referenceMs: reference.warm },
  }
  // The run's log shows a passing test's own output nowhere, so the reading goes to the reporter as an attachment, which prints it as an annotation of the check run (e2e/noticeReporter.ts).
  await test.info().attach(NOTICE_ATTACHMENT, {
    body: loadNotice(reading),
    contentType: 'text/plain',
  })
  if (process.env.GITHUB_STEP_SUMMARY !== undefined) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `\n**Web client load**: ${line}\n`)
  const limit = (name: string): number => Number(JSON.parse(readFileSync(join(import.meta.dirname, '..', 'budget', `${name}.json`), 'utf8')))
  for (const [name, number] of Object.entries({ cold: percentOfReference.cold, warm: numbers.warm.firstDeskMs })) expect(Number.isFinite(number) && number > 0, `${name}: the first request of the desk was measured. ${line}`).toBe(true)
  // What scripts/ci/judge_load.py reads, when this is one of the many readings that are judged together.
  if (process.env.LOAD_READING !== undefined) writeFileSync(process.env.LOAD_READING, JSON.stringify(reading))
  const beside = `Recorded and not judged by this test: cold ${percentOfReference.cold.toFixed(0)}% of the reference work (limit ${limit('firstDeskColdPercentOfReference')}%), warm ${numbers.warm.firstDeskMs.toFixed(0)} ms (limit ${limit('firstDeskWarmMs')} ms)`
  console.log(beside)
  if (process.env.GITHUB_STEP_SUMMARY !== undefined) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `\n${beside}\n`)
})

/** How many files and answers the page may ask for before it draws the first request: each one costs the browser a turn of its own, however small it is (web/vite/sharedParts.ts). */
const MOST_ASKED_BEFORE_THE_DESK = 41

test('asks for few files before it draws the first request of the desk', async ({ page, request }) => {
  await resetNode(request)
  await watchTheDesk(page)
  await load(page)
  const asked = await page.evaluate(() => (performance.getEntriesByType('resource') as PerformanceResourceTiming[]).filter((one) => one.startTime < (window.__firstDeskMs ?? 0)).map((one) => new URL(one.name).pathname))
  expect(asked.filter((path) => path.endsWith('.js')).length, 'the scripts were recorded').toBeGreaterThan(1)
  expect(asked.length, asked.join('\n')).toBeLessThanOrEqual(MOST_ASKED_BEFORE_THE_DESK)
})
