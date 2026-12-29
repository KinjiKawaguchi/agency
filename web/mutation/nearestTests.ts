// The tests that stand nearest to the lines a pull request changes: the ones a run of mutation testing puts its mutants to. Pure: the sources come in as text.
//
// Stryker's own choice (the tests that import the changed file, directly or through any file) takes the half of the suite that renders the whole app for a file
// that a screen shows, and its first run, before any mutant, takes minutes. A file's nearest tests are the ones that import it, or, when none does, the ones
// that import a file that imports it, and so on outward, and the first distance that holds a test is the one taken. A test helper (src/test/) is never
// walked through: it is how every test of the app reaches every file.

/** The client's sources by path from the client's folder (`src/talk/a.ts`), with their text. */
export type Sources = Readonly<Record<string, string>>

const SPECIFIER = /(?:from|import)\s*\(?\s*['"](\.{1,2}(?:\/[^'"]*)?|@\/[^'"]+)['"]/g
const SUFFIXES = ['', '.ts', '.tsx', '/index.ts', '/index.tsx']

export const isTestFile = (file: string): boolean => /\.test\.tsx?$/.test(file)
const isTestHelper = (file: string): boolean => file.startsWith('src/test/') && !isTestFile(file)

function normalized(path: string): string {
  const parts = path.split('/').reduce<string[]>((kept, part) => {
    if (part === '' || part === '.') return kept
    return part === '..' ? kept.slice(0, -1) : [...kept, part]
  }, [])
  return parts.join('/')
}

/** The file an import names, relative or from `src/` as `@/…`, when it is one of the sources. */
function resolved(from: string, specifier: string, known: ReadonlySet<string>): string | undefined {
  const base = normalized(specifier.startsWith('@/') ? `src/${specifier.slice(2)}` : `${from.slice(0, from.lastIndexOf('/') + 1)}${specifier}`)
  return SUFFIXES.map((suffix) => `${base}${suffix}`).find((candidate) => known.has(candidate))
}

/** For each file, the files that import it (a package's are left out). */
export function importersOf(sources: Sources): ReadonlyMap<string, readonly string[]> {
  const known = new Set(Object.keys(sources))
  const pairs = Object.entries(sources).flatMap(([file, text]) =>
    [...text.matchAll(SPECIFIER)].flatMap((match) => {
      const target = resolved(file, match[1] ?? '', known)
      return target === undefined ? [] : [[target, file] as const]
    }),
  )
  const byTarget = new Map<string, string[]>()
  for (const [target, importer] of pairs) byTarget.set(target, [...(byTarget.get(target) ?? []), importer])
  return byTarget
}

/** The tests at the shortest distance from `file`, none when no test reaches it without a test helper. */
function nearestTests(file: string, importers: ReadonlyMap<string, readonly string[]>): string[] {
  const walk = (frontier: readonly string[], seen: ReadonlySet<string>): string[] => {
    const next = [...new Set(frontier.flatMap((one) => importers.get(one) ?? []))].filter((one) => !seen.has(one) && !isTestHelper(one))
    if (next.length === 0) return []
    const tests = next.filter(isTestFile)
    if (tests.length > 0) return tests
    return walk(next, new Set([...seen, ...next]))
  }
  return walk([file], new Set([file]))
}

export interface TestChoice {
  /** The test files to run, sorted, each once. */
  readonly testFiles: string[]
  /** The changed files that no test reaches: their mutants have no test to be caught by. */
  readonly untested: string[]
}

export function testsFor(changed: readonly string[], sources: Sources): TestChoice {
  const importers = importersOf(sources)
  const files = [...new Set(changed)].sort()
  const perFile = files.map((file) => ({ file, tests: nearestTests(file, importers) }))
  return {
    testFiles: [...new Set(perFile.flatMap((one) => one.tests))].sort(),
    untested: perFile.filter((one) => one.tests.length === 0).map((one) => one.file),
  }
}
