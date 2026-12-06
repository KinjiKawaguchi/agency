// A generator that gives the same inputs for the same seed, so that a failure of the wire fuzz test is made again: on a machine, in CI, or by another person.
//
//   AGENCY_FUZZ_SEED=<hex>     the run's seed (the default is fixed, so each run has the same inputs)
//   AGENCY_FUZZ_CASES=<n>      random cases for each surface (default 300)
//   AGENCY_FUZZ_EDGES=<n>      at most this many of the values at the edges for each surface, picked by the seed (default all of them)
//   AGENCY_FUZZ_SURFACE=<name> only this surface, with AGENCY_FUZZ_CASE=<n> only this random case; an edge case is named `edge <n>` in the report

export interface FuzzConfig {
  seed: number
  cases: number
  edges: number
  surface: string | undefined
  onlyCase: number | undefined
}

export function fuzzConfig(env: Readonly<Record<string, string | undefined>> = process.env): FuzzConfig {
  const seed = Number.parseInt(env.AGENCY_FUZZ_SEED ?? '', 16)
  const cases = Number.parseInt(env.AGENCY_FUZZ_CASES ?? '', 10)
  const edges = Number.parseInt(env.AGENCY_FUZZ_EDGES ?? '', 10)
  const onlyCase = Number.parseInt(env.AGENCY_FUZZ_CASE ?? '', 10)
  return {
    seed: Number.isNaN(seed) ? 0x2308a6e7 : seed >>> 0,
    cases: Number.isNaN(cases) ? 300 : cases,
    edges: Number.isNaN(edges) ? Number.POSITIVE_INFINITY : edges,
    surface: env.AGENCY_FUZZ_SURFACE === '' ? undefined : env.AGENCY_FUZZ_SURFACE,
    onlyCase: Number.isNaN(onlyCase) ? undefined : onlyCase,
  }
}

/** FNV-1a over the text: the seed of one case. */
function hash(text: string): number {
  let value = 0x811c9dc5
  for (let index = 0; index < text.length; index += 1) {
    value ^= text.charCodeAt(index)
    value = Math.imul(value, 0x01000193)
  }
  return value >>> 0
}

/** mulberry32: small, fast, and good enough to spread the cases. */
export class FuzzRandom {
  private state: number

  constructor(seed: number) {
    this.state = seed >>> 0
  }

  /** The generator of one case of one surface: independent of the others, so that one case is run alone. */
  static forCase(seed: number, surface: string, index: number): FuzzRandom {
    return new FuzzRandom(hash(`${seed.toString(16)}:${surface}:${index}`))
  }

  /** A number in [0, 1). */
  next(): number {
    this.state = (this.state + 0x6d2b79f5) >>> 0
    let mixed = Math.imul(this.state ^ (this.state >>> 15), 1 | this.state)
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296
  }

  /** An integer in [0, below). */
  int(below: number): number {
    return Math.floor(this.next() * below)
  }

  chance(percent: number): boolean {
    return this.next() * 100 < percent
  }

  pick<T>(items: readonly T[]): T {
    return items[this.int(items.length)] as T
  }
}
