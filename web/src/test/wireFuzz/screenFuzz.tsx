import { existsSync } from 'node:fs'
import { join } from 'node:path'
import { cleanup } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApiClient } from '../../api/client'
import { memoryKeyStore, renderApp } from '../render'
import { createTestNode } from '../testDevice'
import { attempt, FULL_NODE, isNamedError } from './harness'
import { edgeInputs } from './edges'
import { keysOfAll, makeInput, type Body } from './mutations'
import { FuzzRandom, fuzzConfig } from './random'
import { NOT_SHOWN, SCREENS } from './screens'
import { SURFACES, type Surface } from './surfaces'
import { write } from './tree'

// What the screens do with an answer they were not promised: no error that a reader or a screen does not name, and no blank page (agency#2308, item 3). For each call of the client
// (`SURFACES`), each screen that shows it (`SCREENS`) is rendered whole, in the app, against a node that answers every other path well and this path with a mutated fixture, an edge value
// or random JSON (the same inputs as `api/wireFuzz.test.ts`, fewer of them: a render costs more than a read). Two things are asserted of each render: nothing was thrown that is not an
// `ApiError`, a `SignInExpiredError` or an `UnsafeSegment` (a `TypeError` in a screen that a boundary caught is a defect too, however well it is hidden), and the page is
// not blank (the navigation and some text are still there). `AGENCY_FUZZ_RENDER_CASES` sets how many random cases each call has (default 12), `AGENCY_FUZZ_RENDER_EDGES` how many values at the edges (default 12).
//
// A render is mostly waiting (`settle`), so the calls are shared out over files (`src/app/wireFuzzScreens.N.test.tsx`, each `describeScreenFuzz(N, PARTS)`): vitest runs the files in workers
// side by side and `--shard` spreads them over the parts of the job, where one file of all the calls was one worker's five minutes.

/** How many files share the calls: `src/app/wireFuzzScreens.1.test.tsx` to `.N.test.tsx`, each with its number. */
export const SCREEN_FUZZ_PARTS = 6

const config = fuzzConfig()
const RENDER_CASES = Number.parseInt(process.env.AGENCY_FUZZ_RENDER_CASES ?? '', 10) || 12
const EDGE_CASES = Number.parseInt(process.env.AGENCY_FUZZ_RENDER_EDGES ?? '', 10) || 12
const shown = SURFACES.filter((surface) => SCREENS[surface.name] !== undefined)
const allFixtures = SURFACES.flatMap((surface) => surface.fixtures)
const keys = keysOfAll(allFixtures)

let thrown: unknown[] = []
const onWindowError = (event: ErrorEvent): void => {
  thrown.push(event.error ?? event.message)
  event.preventDefault()
  event.stopImmediatePropagation()
}

beforeEach(() => {
  thrown = []
  window.addEventListener('error', onWindowError, true)
  // React reports an error a boundary caught through the console, with the error as an argument.
  vi.spyOn(console, 'error').mockImplementation((...args: unknown[]) => {
    for (const arg of args) if (arg instanceof Error) thrown.push(arg)
  })
})

afterEach(() => {
  window.removeEventListener('error', onWindowError, true)
  vi.useRealTimers()
  vi.restoreAllMocks()
  cleanup()
})

/** Waits until nothing shows it is busy and no new path was asked for during a short while, at most three seconds; with `wanted`, not before that path was asked for. */
// Measured with `performance.now()`, not `Date.now()`: a test may stop the date (see below), and the waits must still end.
async function settle(paths: ReadonlySet<string>, wanted?: string): Promise<void> {
  const until = performance.now() + 3000
  let quietSince = performance.now()
  let seen = paths.size
  while (performance.now() < until && (performance.now() - quietSince < 200 || (wanted !== undefined && !paths.has(wanted)))) {
    await new Promise((resolve) => setTimeout(resolve, 25))
    if (paths.size !== seen || document.querySelector('[aria-busy="true"]') !== null) {
      seen = paths.size
      quietSince = performance.now()
    }
  }
}

/** How long a page's code may take on a busy machine; with the two waits around it, less than a test has. */
const CODE_MS = 12_000

/** Waits until the code the page loads on demand is there; one whose code never comes is told as that, and not as a page that does not ask. */
async function codeOf(address: string): Promise<void> {
  let timer: ReturnType<typeof setTimeout> | undefined
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Error(`${address} did not load its code in ${CODE_MS} ms`)), CODE_MS)
  })
  await Promise.race([vi.dynamicImportSettled(), late]).finally(() => clearTimeout(timer))
}

/** The app at the address, against a node that answers the surface's path with the bytes. */
async function render(surface: Surface, address: string, body: Body, status: number, isAsked = false): Promise<{ container: HTMLElement; paths: Set<string> }> {
  const node = createTestNode(FULL_NODE)
  const paths = new Set<string>()
  const client = createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    paths.add(path)
    if (path === '/api/about' && surface.name === 'orgPermissions') {
      const about = await (await node.handle(request)).json()
      return Response.json({ ...about, capabilities: [...about.capabilities, 'orgPermissions'] })
    }
    if (path !== surface.path) return node.handle(request)
    return new Response(status === 204 || status === 205 || status === 304 ? null : (body as BodyInit), { status, headers: { 'content-type': 'application/json' } })
  })
  const { container } = renderApp({ path: address, node, client, ...(isFirstPage(address) ? { enrolled: false, keyStore: memoryKeyStore() } : { enrolled: true }) })
  await settle(paths, isAsked ? surface.path : undefined)
  // On a busy machine the page's code alone can take the three seconds, and what comes late with it is no page that does not ask: the wait starts again once the code is there.
  if (isAsked && !paths.has(surface.path)) {
    await codeOf(address)
    await settle(paths, surface.path)
  }
  return { container, paths }
}

/** A render once the code it loads on demand is there: a unit's tab draws nothing while its code loads, which `settle` cannot tell from a page that is done. */
async function renderWithItsCode(surface: Surface, address: string, body: Body, status: number): Promise<void> {
  const { paths } = await render(surface, address, body, status)
  await vi.dynamicImportSettled()
  await settle(paths)
}

const violationsOf = (): string[] => thrown.filter((error) => !isNamedError(error)).map((error) => (error instanceof Error ? `${error.name}: ${error.message.slice(0, 160)}\n${error.stack?.split('\n').find((line) => line.includes('/src/') && !line.includes('/test/')) ?? ''}` : String(error).slice(0, 160)))

/** The claim page is a person's first page: they are not enrolled yet, and it has none of the app's bar. */
const isFirstPage = (address: string): boolean => address === '/claim' || address.startsWith('/claim/')

const isBlank = (container: HTMLElement, address: string): boolean => (!isFirstPage(address) && container.querySelector('nav') === null) || (document.body.textContent ?? '').trim() === ''

/** The violations that differ in what was thrown and where, one of each with how many there are. */
const distinct = (violations: readonly string[]): string => {
  const kind = (violation: string): string => violation.split('\n').slice(1, 3).join(' | ').trim() || violation.slice(0, 100)
  return [...new Set(violations.map(kind))].map((one) => `${violations.filter((violation) => kind(violation) === one).length}x ${one}\n    e.g. ${violations.find((violation) => kind(violation) === one)?.split('\n')[0] ?? ''}`).join('\n\n')
}

interface Input {
  label: string
  body: Body
  status: number
}

/** The answers a screen is rendered with for a call: mutated fixtures and random JSON (a few with an error status), then values at the edges of the fixtures. */
function inputsOf(surface: Surface): Input[] {
  const inputs: Input[] = []
  for (let index = 0; index < RENDER_CASES; index += 1) {
    const random = FuzzRandom.forCase(config.seed, `render ${surface.name}`, index)
    inputs.push({ label: `case ${index}`, body: makeInput([...surface.fixtures, ...surface.fixtures, random.pick(allFixtures)], keys, random), status: random.chance(85) ? 200 : random.pick([400, 403, 404, 500, 503]) })
  }
  const random = FuzzRandom.forCase(config.seed, `edges ${surface.name}`, 0)
  const edges = surface.fixtures.flatMap((fixture) => edgeInputs(fixture))
  for (let index = 0; index < EDGE_CASES; index += 1) inputs.push({ label: `edge ${index}`, body: write(random.pick(edges)), status: 200 })
  return inputs
}

/** What a screen says of a failure that gives a reason: the reason itself differs between two refusals, the words around it do not. */
const REASON = '«reason»'

/** The words of a page without its numbers (a countdown, a count or a time differs between two renders without the words differing) and with the reason of the refusal masked. */
const wordsOf = (reason: string): string => (document.body.textContent ?? '').replaceAll(reason, REASON).replace(/\d+/g, '#')

/** The first place where two texts differ, with a little of each around it. */
function firstDifference(expected: string, actual: string): string {
  let at = 0
  while (at < expected.length && at < actual.length && expected[at] === actual[at]) at += 1
  const around = (text: string): string => text.slice(Math.max(0, at - 50), at + 90)
  return `at ${at}: expected "${around(expected)}" but the page says "${around(actual)}"`
}

const NODE_REASON = 'The node could not answer.'

/** Answers that no call reads, whatever it promises: the ones a screen meets when a node is not what it says it is. */
const UNREADABLE_PROBES: readonly Body[] = ['null', '"text"', '[]', '{}', '{"zz":[1,2]}', 'not json', '{"a":']

/** The calls whose failure the screens do not tell, each with why. */
const NOT_TOLD: Readonly<Record<string, string>> = {
  about: 'it only gates features (what the node can do, whether it signs out): no screen shows the answer, so a failed read has no words to say',
}

/** The calls of one part: the ones at `part` (from 1) of every `parts` in the list of calls, so that the files keep to the same share whatever the file count is. */
export function describeScreenFuzz(part: number, parts: number): void {
  const mine = (surface: Surface): boolean => shown.indexOf(surface) % parts === part - 1 && (config.surface === undefined || config.surface === surface.name)
  const chosen = shown.filter(mine)
  describe('every screen that shows a call is asked for its path', () => {
    it.each(chosen.map((surface) => [surface.name, surface] as const))('%s', async (_name, surface) => {
      for (const address of SCREENS[surface.name] ?? []) {
        const { paths } = await render(surface, address, write(surface.fixtures[0] ?? null), 200, true)
        expect(paths, `${address} does not ask for ${surface.path}`).toContain(surface.path)
        cleanup()
      }
    })

    it.runIf(part === 1)('every part has its file', () => {
      const missing = Array.from({ length: parts }, (_, index) => `wireFuzzScreens.${index + 1}.test.tsx`).filter((name) => !existsSync(join(import.meta.dirname, '..', '..', 'app', name)))
      expect(missing).toEqual([])
    })

    it.runIf(part === 1)('every call has a screen, or says why not', () => {
      const named = new Set([...Object.keys(SCREENS), ...Object.keys(NOT_SHOWN)])
      expect(SURFACES.map((surface) => surface.name).filter((name) => !named.has(name))).toEqual([])
    })
  })

  describe('mutated, edge and random answers draw no unnamed error and no blank page', () => {
    it.each(chosen.map((surface) => [surface.name, surface] as const))('%s', async (_name, surface) => {
      const violations: string[] = []
      const inputs = inputsOf(surface)
      for (const address of SCREENS[surface.name] ?? []) {
        for (const input of inputs) {
          thrown = []
          const { container } = await render(surface, address, input.body, input.status)
          const found = violationsOf()
          if (found.length > 0) violations.push(`${address} ${input.label} (seed ${config.seed.toString(16)}, status ${input.status}): ${found[0]}\n      input: ${(typeof input.body === 'string' ? input.body : '<bytes>').slice(0, 300)}`)
          else if (isBlank(container, address)) violations.push(`${address} ${input.label} (seed ${config.seed.toString(16)}): the page is blank\n      input: ${(typeof input.body === 'string' ? input.body : '<bytes>').slice(0, 300)}`)
          cleanup()
        }
      }
      expect(violations.length === 0 ? '' : `${violations.length} renders drew an unnamed error or a blank page:\n\n${distinct(violations)}`).toBe('')
    }, 600_000)
  })

  describe('an answer that cannot be read is told as a node that could not answer is', () => {
    it.each(chosen.filter((surface) => NOT_TOLD[surface.name] === undefined).map((surface) => [surface.name, surface] as const))('%s', async (_name, surface) => {
      const unreadable: Array<{ body: Body; reason: string }> = []
      const candidates: Body[] = [...UNREADABLE_PROBES, ...inputsOf(surface).filter((input) => input.status === 200).map((input) => input.body)]
      for (const body of candidates) {
        if (unreadable.length >= RENDER_CASES) break
        const outcome = await attempt(surface, body, 200)
        if (!outcome.value && outcome.refusal !== undefined) unreadable.push({ body, reason: outcome.refusal.message })
      }
      expect(unreadable.length, `no input of ${surface.name} was refused, so nothing was compared`).toBeGreaterThan(0)
      // The renders compared must be of one moment: the mock's activity is made from the time (5-second buckets over the last hour), so
      // two renders a few seconds apart, as on a loaded machine, would show different events. Only the date stops; timers run.
      vi.useFakeTimers({ toFake: ['Date'], now: Date.now() })
      const differences: string[] = []
      for (const address of SCREENS[surface.name] ?? []) {
        // The first render of an address loads the page's lazy parts, which a later one finds there: it is not the one to compare with.
        await renderWithItsCode(surface, address, write(surface.fixtures[0] ?? null), 200)
        cleanup()
        await renderWithItsCode(surface, address, `{"error":"${NODE_REASON}"}`, 503)
        const expected = wordsOf(NODE_REASON)
        cleanup()
        for (const { body, reason } of unreadable) {
          await render(surface, address, body, 200)
          const actual = wordsOf(reason)
          if (actual !== expected) differences.push(`${address} (input: ${(typeof body === 'string' ? body : '<bytes>').slice(0, 120)}): ${firstDifference(expected, actual)}`)
          cleanup()
        }
      }
      vi.useRealTimers()
      expect(differences.length === 0 ? '' : `${differences.length} unreadable answers were not told as a refused read is:\n${differences.slice(0, 5).join('\n')}`).toBe('')
    }, 600_000)
  })
}
