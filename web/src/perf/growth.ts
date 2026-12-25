// What one pull request adds to the weight of the client, judged against the base it is made on (web/budget.json holds the ceilings; this holds
// the growth). A ceiling is a number every pull request that grows something has to share, and two that each fit it can be over it together;
// the growth of one pull request is its own, so two that each pass cannot fail on it together, and a ceiling is moved by a pull request that
// means to move it, never in passing.
import { chunkName, kb, loadOf, type Asset } from './budget.ts'

/** The most one pull request may add, in gzip bytes. */
export interface Growth {
  /** To the script every page loads. */
  initialJsGzip: number
  /** To what loading one lazy chunk takes, for a chunk the base has too (a new chunk is held to `loadDefaultGzip` by the ceilings). */
  loadGzip: number
  /** The same for a chunk that may for a while take more than that, by its name without the hash. */
  loadGzipOf: Record<string, number>
}

/** What the growth is measured on, and what it is allowed to be: the allowance is the base's, so that a pull request cannot raise its own. */
export interface Weight {
  initialJsGzip: number
  /** What loading a lazy chunk takes, by its name without the hash; of two chunks of one name, the heavier. */
  loadGzip: Record<string, number>
  growth: Growth
}

export function weightOf(assets: readonly Asset[], growth: Growth): Weight {
  const byFile = new Map(assets.map((one) => [one.file, one]))
  const loads = new Map<string, number>()
  for (const one of assets.filter((asset) => !asset.isInitial && asset.kind === 'js')) {
    const name = chunkName(one.file)
    const load = loadOf(one, byFile).gzip
    const earlier = loads.get(name)
    loads.set(name, earlier === undefined ? load : Math.max(earlier, load))
  }
  const initialJsGzip = assets.filter((one) => one.kind === 'js' && one.isInitial).reduce((total, one) => total + one.gzip, 0)
  return { initialJsGzip, loadGzip: Object.fromEntries(loads), growth }
}

/** What the pull request adds beyond its allowance, one sentence for each; nothing when it adds no more than that. */
export function grewTooMuch(base: Weight, head: Weight): string[] {
  const found: string[] = []
  const initial = head.initialJsGzip - base.initialJsGzip
  if (initial > base.growth.initialJsGzip) {
    found.push(`The script every page loads grew by ${kb(initial)} gzipped (${kb(base.initialJsGzip)} to ${kb(head.initialJsGzip)}); one pull request may add ${kb(base.growth.initialJsGzip)}.`)
  }
  for (const [name, load] of Object.entries(head.loadGzip)) {
    // Stryker disable next-line all: a name the base lacks reads as undefined (or, as a name of an object's own property, a function), and either gives a sum that is NaN, never greater than the allowance: the same answer as the skip
    const before = Object.hasOwn(base.loadGzip, name) ? base.loadGzip[name] : undefined
    // Stryker disable next-line all: without the skip the growth of a chunk the base lacks is NaN, never greater than the allowance (the type says so; this is the explicit form)
    if (before === undefined) continue
    const allowed = Object.hasOwn(base.growth.loadGzipOf, name) ? (base.growth.loadGzipOf[name] as number) : base.growth.loadGzip
    if (load - before > allowed) {
      found.push(`Loading the chunk ${name} grew by ${kb(load - before)} gzipped (${kb(before)} to ${kb(load)}); one pull request may add ${kb(allowed)}.`)
    }
  }
  return found
}
