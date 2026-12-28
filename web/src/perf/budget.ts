// What the built client weighs, and the budget it is held to (web/budget/). The sizes are what the browser downloads:
// gzip, with the bytes before it for reference.
//
// What matters to a person is what one page loads, so that is what the budget holds strictly: the script every page loads, and
// what loading one lazy chunk takes (the chunk and the lazy chunks it needs to run). A feature that adds a screen adds a chunk, and
// is held to that chunk's own limit, never to the weight of all the other screens: the total of all the script is a ceiling with
// room, looked at when a release is made, so that no feature has to move it.

import type { Growth } from './growth.ts'
import { failing, type Judging } from './judging.ts'

export interface Asset {
  /** The file name under dist/assets, with its hash. */
  file: string
  kind: 'js' | 'css'
  /** Loaded with the page itself (`index.html` names it), not when a screen asks for it. */
  isInitial: boolean
  /** The files this one needs before it runs: what it imports statically (`import ... from`), not what it asks for later (`import()`). */
  imports?: readonly string[]
  /** The files this one asks for later (`import()`): when one of them loads, this one and all it needs are in the browser already. */
  lazyImports?: readonly string[]
  raw: number
  gzip: number
}

export interface Budget {
  /** What every page loads before anything is drawn, in gzip bytes. */
  initialJsGzip: number
  initialCssGzip: number
  /** What loading a chunk takes when a screen asks for it (the chunk and the lazy chunks it imports, not the script every page has), by its name without the hash; `loadDefaultGzip` for one that is not named. */
  loadGzip: Record<string, number>
  loadDefaultGzip: number
  /** A ceiling for all the script of the client, initial and lazy, in gzip bytes. It has room on purpose: a screen's own limit is what holds its weight. */
  totalJsGzip: number
  /** What one pull request may add to the weight, against the base it is made on (check-growth.ts). The base's number is the one that holds. */
  growth: Growth
}

/** The text of each file of `web/budget/`, by its path under that folder: `initialJsGzip.json`, `chunks/Markdown.json`, `growth/Markdown.json`. */
export type BudgetFiles = Readonly<Record<string, string>>

/**
 * The limits are one to a file, each file one whole number, so that two pull requests that raise different limits edit different
 * files and merge without a conflict (the rows of one file next to each other conflict, though the two disagree about nothing).
 */
const SCALAR_LIMITS = [
  'initialJsGzip',
  'initialCssGzip',
  'loadDefaultGzip',
  'totalJsGzip',
  'growthInitialJsGzip',
  'growthLoadGzip',
] as const

/** The limits of the load test (e2e/load.spec.ts reads them itself): not of the weight, so the weighing does not need them, but each is a whole number when it is there. */
const LOAD_TEST_LIMITS = ['firstDeskColdPercentOfReference', 'firstDeskWarmMs'] as const

/** Limits that a base of a pull request may hold in its own `web/budget/` and this script does not read: the base is weighed with the scripts of the pull request (growth-against-base.sh). */
const BASE_ONLY_LIMITS = ['firstDeskColdMs', 'firstDeskWarmPercentOfReference'] as const

function limitOf(path: string, text: string): number {
  const refusal = new Error(`web/budget/${path}: a limit is one whole number of bytes above zero (for the load test, a percent or milliseconds).`)
  let value: unknown
  try {
    value = JSON.parse(text)
  } catch {
    throw refusal
  }
  // Number.isSafeInteger is true only for a number, so the value is one past it.
  if (!Number.isSafeInteger(value) || (value as number) <= 0) throw refusal
  return value as number
}

/** The budget the files of `web/budget/` say. A file that is no limit, and a limit with no file, are refused, never skipped. */
export function budgetFromFiles(files: BudgetFiles): Budget {
  const scalars = new Map<string, number>()
  const chunks: [string, number][] = []
  const growths: [string, number][] = []
  for (const [path, text] of Object.entries(files)) {
    const chunk = /^chunks\/([A-Za-z0-9_-]+)\.json$/.exec(path)
    const growth = /^growth\/([A-Za-z0-9_-]+)\.json$/.exec(path)
    const scalar = /^([A-Za-z]+)\.json$/.exec(path)
    if (chunk !== null) chunks.push([chunk[1] as string, limitOf(path, text)])
    else if (growth !== null) growths.push([growth[1] as string, limitOf(path, text)])
    else if (scalar !== null && (SCALAR_LIMITS as readonly string[]).includes(scalar[1] as string)) scalars.set(scalar[1] as string, limitOf(path, text))
    else if (scalar !== null && (LOAD_TEST_LIMITS as readonly string[]).includes(scalar[1] as string)) limitOf(path, text)
    else if (scalar !== null && (BASE_ONLY_LIMITS as readonly string[]).includes(scalar[1] as string)) continue
    else throw new Error(`web/budget/${path} is not a limit: a limit is web/budget/<name>.json for ${SCALAR_LIMITS.join(', ')}, or web/budget/chunks/<chunk name>.json, or web/budget/growth/<chunk name>.json; and ${LOAD_TEST_LIMITS.join(', ')} for the load test.`)
  }
  const limit = (name: (typeof SCALAR_LIMITS)[number]): number => {
    const found = scalars.get(name)
    if (found === undefined) throw new Error(`web/budget/${name}.json is missing.`)
    return found
  }
  return {
    initialJsGzip: limit('initialJsGzip'),
    initialCssGzip: limit('initialCssGzip'),
    loadGzip: Object.fromEntries(chunks),
    loadDefaultGzip: limit('loadDefaultGzip'),
    totalJsGzip: limit('totalJsGzip'),
    growth: { initialJsGzip: limit('growthInitialJsGzip'), loadGzip: limit('growthLoadGzip'), loadGzipOf: Object.fromEntries(growths) },
  }
}

/** The files a built script imports statically, as `./name.js`: `import{a}from"./x.js"`, `import"./x.js"` and `export*from"./x.js"`, and not `import("./x.js")`. */
export function staticImports(source: string): string[] {
  // stand-in-ok(index): a group of the pattern that always matched, read from the built script; no value of the node
  return [...new Set([...source.matchAll(/(?:\bfrom|\bimport)\s*["']\.\/([^"'/]+\.js)["']/g)].map((found) => found[1] ?? ''))]
}

/** The files this one asks for later, as `./name.js`: `import("./x.js")` and `` import(`./x.js`) ``, the forms a build writes for a lazy screen. */
export function lazyImports(source: string): string[] {
  // stand-in-ok(index): a group of the pattern that always matched, read from the built script; no value of the node
  return [...new Set([...source.matchAll(/\bimport\s*\(\s*[`"']\.\/([^`"'/]+\.js)[`"']\s*\)/g)].map((found) => found[1] ?? ''))]
}

/** The lazy files `file` needs to run, itself among them, each once: what it imports statically, directly or through another, and nothing every page has. */
function neededBy(file: string, byFile: ReadonlyMap<string, Asset>): Map<string, Asset> {
  const seen = new Map<string, Asset>()
  const visit = (name: string): void => {
    const one = byFile.get(name)
    if (one === undefined) throw new Error(`${name} is imported and is not in the build`)
    if (one.isInitial || seen.has(name)) return
    seen.set(name, one)
    // stand-in-ok(index): no file to follow when a script imports none; read from the built script, no value of the node
    for (const next of one.imports ?? []) visit(next)
  }
  visit(file)
  return seen
}

/**
 * What the browser has already when `file` loads: a chunk is asked for by the code of another (its `import()`), so what that one needs is
 * in the browser first. Where several ask for it, only what all of them need; where one of them is loaded with every page, nothing more
 * than the script every page has.
 */
function loadedBefore(file: string, byFile: ReadonlyMap<string, Asset>): Set<string> {
  // stand-in-ok(index): no file to ask for when a script has no import(); read from the built script, no value of the node
  const askers = [...byFile.values()].filter((one) => one.file !== file && (one.lazyImports ?? []).includes(file))
  const [first, ...rest] = askers.map((one) => neededBy(one.file, byFile))
  if (first === undefined) return new Set()
  return new Set([...first.keys()].filter((name) => rest.every((other) => other.has(name))))
}

/**
 * What loading `asset` takes: its own size and that of every lazy file it needs, directly or through another, and nothing the browser has
 * already when it is asked for: the script every page loads, and what the chunk that asks for it needs (a tab is not charged for its page).
 */
export function loadOf(asset: Asset, byFile: ReadonlyMap<string, Asset>): { gzip: number; files: string[] } {
  const there = loadedBefore(asset.file, byFile)
  const files = [...neededBy(asset.file, byFile).values()].filter((one) => one.file === asset.file || !there.has(one.file))
  return { gzip: files.reduce((total, one) => total + one.gzip, 0), files: files.map((one) => one.file) }
}

/** `Markdown-BvnFk_b2.js` is `Markdown`: the hash Vite adds is dropped. */
export const chunkName = (file: string): string => file.replace(/\.(js|css)$/, '').replace(/-[A-Za-z0-9_-]{8}$/, '')

export const kb = (bytes: number): string => `${(bytes / 1000).toFixed(1)} kB`

const sum = (assets: readonly Asset[], pick: (asset: Asset) => number): number => assets.reduce((total, one) => total + pick(one), 0)

/** What is over the budget, one sentence for each; nothing when the client is within it. */
export function overBudget(assets: readonly Asset[], budget: Budget): string[] {
  const found: string[] = []
  const initialJs = sum(assets.filter((one) => one.kind === 'js' && one.isInitial), (one) => one.gzip)
  const initialCss = sum(assets.filter((one) => one.kind === 'css' && one.isInitial), (one) => one.gzip)
  const totalJs = sum(assets.filter((one) => one.kind === 'js'), (one) => one.gzip)
  if (initialJs > budget.initialJsGzip) found.push(`The script every page loads is ${kb(initialJs)} gzipped; the budget is ${kb(budget.initialJsGzip)}.`)
  if (initialCss > budget.initialCssGzip) found.push(`The style every page loads is ${kb(initialCss)} gzipped; the budget is ${kb(budget.initialCssGzip)}.`)
  if (totalJs > budget.totalJsGzip) found.push(`All the script is ${kb(totalJs)} gzipped; the budget is ${kb(budget.totalJsGzip)}.`)
  const byFile = new Map(assets.map((one) => [one.file, one]))
  for (const one of assets.filter((asset) => !asset.isInitial && asset.kind === 'js')) {
    const name = chunkName(one.file)
    const limit = Object.hasOwn(budget.loadGzip, name) ? budget.loadGzip[name] : undefined
    const allowed = limit ?? budget.loadDefaultGzip
    const load = loadOf(one, byFile)
    if (load.gzip > allowed) {
      const needs = load.files.length > 1 ? ` (with ${load.files.length - 1} it needs)` : ''
      found.push(`Loading the chunk ${name}${needs} takes ${kb(load.gzip)} gzipped; ${limit === undefined ? 'a chunk with no name in the budget may take' : 'the budget is'} ${kb(allowed)}.`)
    }
  }
  return found
}

/** The limits for a chunk that the build does not have, one sentence for each: a chunk that was renamed or taken out leaves its file behind. */
export function unusedLimits(assets: readonly Asset[], budget: Budget): string[] {
  const built = new Set(assets.filter((one) => one.kind === 'js' && !one.isInitial).map((one) => chunkName(one.file)))
  const files = [...Object.keys(budget.loadGzip).map((name) => ['chunks', name] as const), ...Object.keys(budget.growth.loadGzipOf).map((name) => ['growth', name] as const)]
  return files
    .filter(([, name]) => !built.has(name))
    .map(([folder, name]) => `The budget has a limit for the chunk ${name}, and the build has no such chunk: take web/budget/${folder}/${name}.json out, or name the chunk it is now.`)
}

/** Everything that fails the build: what is over a limit, while the limits are judged, then the limits that name no chunk, always. */
export const budgetProblems = (assets: readonly Asset[], budget: Budget, judging: Judging): string[] => [...failing(overBudget(assets, budget), judging), ...unusedLimits(assets, budget)]

const MIN_ROOM = 2000
const NEAR_ROOM = 1000
const TOTAL_SHARE = 0.9

/**
 * The ceiling for something that weighs `measured` now and grew by `growth` over the days measured: room for as much growth again, and at least 2 kB, rounded up
 * to 100 B. A ceiling is for a jump (a library pulled into a screen by mistake), not for the weight a feature adds, so a feature pull request does not move it.
 */
export const ceilingOf = (measured: number, growth: number): number => Math.ceil((measured + Math.max(MIN_ROOM, growth)) / 100) * 100

/**
 * One sentence for each ceiling that a release should look at: the script every page loads, the style, a lazy chunk (against its own limit, or the default) with less than
 * 1 kB of room left, and all the script past 90% of its ceiling. None for a client with room everywhere. A ceiling that is met is raised in a pull request of its own that
 * says what grew (docs/releasing.md, step 7).
 */
export function ceilingNotes(assets: readonly Asset[], budget: Budget): string[] {
  const notes: string[] = []
  const near = (what: string, size: number, ceiling: number): void => {
    if (size > ceiling - NEAR_ROOM) notes.push(`${what} is ${kb(size)} gzipped; its ceiling is ${kb(ceiling)}, ${kb(Math.max(0, ceiling - size))} of room left.`)
  }
  near('The script every page loads', sum(assets.filter((one) => one.kind === 'js' && one.isInitial), (one) => one.gzip), budget.initialJsGzip)
  near('The style every page loads', sum(assets.filter((one) => one.kind === 'css' && one.isInitial), (one) => one.gzip), budget.initialCssGzip)
  const byFile = new Map(assets.map((one) => [one.file, one]))
  for (const one of assets.filter((asset) => !asset.isInitial && asset.kind === 'js')) {
    const name = chunkName(one.file)
    near(`Loading the chunk ${name}`, loadOf(one, byFile).gzip, Object.hasOwn(budget.loadGzip, name) ? (budget.loadGzip[name] as number) : budget.loadDefaultGzip)
  }
  const total = sum(assets.filter((one) => one.kind === 'js'), (one) => one.gzip)
  if (total > budget.totalJsGzip * TOTAL_SHARE) notes.push(`All the script is ${Math.round((total / budget.totalJsGzip) * 100)}% of its ceiling (${kb(total)} of ${kb(budget.totalJsGzip)}).`)
  return notes
}
