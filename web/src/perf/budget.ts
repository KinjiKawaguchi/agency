// What the built client weighs, and the budget it is held to (web/budget/). The sizes are what the browser downloads:
// gzip, with the bytes before it for reference.
//
// What matters to a person is what one page loads, so that is what the budget holds strictly: the script every page loads, and
// what loading one lazy chunk takes (the chunk and the lazy chunks it needs to run). A feature that adds a screen adds a chunk, and
// is held to that chunk's own limit, never to the weight of all the other screens: the total of all the script is a ceiling with
// room, looked at when a release is made, so that no feature has to move it.

import type { Growth } from './growth.ts'

export interface Asset {
  /** The file name under dist/assets, with its hash. */
  file: string
  kind: 'js' | 'css'
  /** Loaded with the page itself (`index.html` names it), not when a screen asks for it. */
  isInitial: boolean
  /** The files this one needs before it runs: what it imports statically (`import ... from`), not what it asks for later (`import()`). */
  imports?: readonly string[]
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
  /** Milliseconds from the navigation to the first request drawn on the desk, in the fixed setup of e2e/load.spec.ts (median). */
  firstDeskMs: { cold: number; warm: number }
  /** What one pull request may add to the weight, against the base it is made on (check-growth.ts). The base's number is the one that holds. */
  growth: Growth
}

/** The text of each file of `web/budget/`, by its path under that folder: `initialJsGzip.json`, `chunks/Markdown.json`. */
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
  'firstDeskColdMs',
  'firstDeskWarmMs',
  'growthInitialJsGzip',
  'growthLoadGzip',
] as const

function limitOf(path: string, text: string): number {
  const refusal = new Error(`web/budget/${path}: a limit is one whole number of bytes above zero (milliseconds for the first desk).`)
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
  for (const [path, text] of Object.entries(files)) {
    const chunk = /^chunks\/([A-Za-z0-9_-]+)\.json$/.exec(path)
    const scalar = /^([A-Za-z]+)\.json$/.exec(path)
    if (chunk !== null) chunks.push([chunk[1] as string, limitOf(path, text)])
    else if (scalar !== null && (SCALAR_LIMITS as readonly string[]).includes(scalar[1] as string)) scalars.set(scalar[1] as string, limitOf(path, text))
    else throw new Error(`web/budget/${path} is not a limit: a limit is web/budget/<name>.json for ${SCALAR_LIMITS.join(', ')}, or web/budget/chunks/<chunk name>.json.`)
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
    firstDeskMs: { cold: limit('firstDeskColdMs'), warm: limit('firstDeskWarmMs') },
    growth: { initialJsGzip: limit('growthInitialJsGzip'), loadGzip: limit('growthLoadGzip') },
  }
}

/** The files a built script imports statically, as `./name.js`: `import{a}from"./x.js"`, `import"./x.js"` and `export*from"./x.js"`, and not `import("./x.js")`. */
export function staticImports(source: string): string[] {
  // stand-in-ok(index): a group of the pattern that always matched, read from the built script; no value of the node
  return [...new Set([...source.matchAll(/(?:\bfrom|\bimport)\s*["']\.\/([^"'/]+\.js)["']/g)].map((found) => found[1] ?? ''))]
}

/** What loading `asset` takes: its own size and that of every lazy file it needs, directly or through another, and nothing the script every page loads already has. */
export function loadOf(asset: Asset, byFile: ReadonlyMap<string, Asset>): { gzip: number; files: string[] } {
  const seen = new Map<string, Asset>()
  const visit = (file: string): void => {
    const one = byFile.get(file)
    if (one === undefined) throw new Error(`${file} is imported and is not in the build`)
    if (one.isInitial || seen.has(file)) return
    seen.set(file, one)
    // stand-in-ok(index): no file to follow when a script imports none; read from the built script, no value of the node
    for (const next of one.imports ?? []) visit(next)
  }
  visit(asset.file)
  return { gzip: [...seen.values()].reduce((total, one) => total + one.gzip, 0), files: [...seen.keys()] }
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
  return Object.keys(budget.loadGzip)
    .filter((name) => !built.has(name))
    .map((name) => `The budget has a limit for the chunk ${name}, and the build has no such chunk: take web/budget/chunks/${name}.json out, or name the chunk it is now.`)
}

/** Everything that keeps the build from meeting its budget: what is over a limit, then the limits that name no chunk. */
export const budgetProblems = (assets: readonly Asset[], budget: Budget): string[] => [...overBudget(assets, budget), ...unusedLimits(assets, budget)]

/** How much of the ceiling on all the script is used, for the note that asks for a look when a release is made; none for a client with no script. */
export const ceilingUsed = (assets: readonly Asset[], budget: Budget): number => sum(assets.filter((one) => one.kind === 'js'), (one) => one.gzip) / budget.totalJsGzip

/** The budget with a margin over what was measured: a tenth more, rounded up to a kilobyte, so an ordinary change does not trip it. */
export const withMargin = (measured: number): number => Math.ceil((measured * 1.1) / 1000) * 1000
