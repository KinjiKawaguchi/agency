// The rule that keeps a screen's reads from skipping the reading type (#1733): a file under `web/src` does not import `useQuery`, `useQueries` or `useInfiniteQuery`
// from `@tanstack/react-query` (those results hold `data` that is `undefined` while loading and while failed, and a count or an empty line drawn from it says "none"
// for a read that has not finished). A screen reads with `useRead` (src/shared/reading/useRead.ts), whose result is a `Reading`. It is plain text work, not a linter: the web
// client's TypeScript 7 has no compiler API for typescript-eslint to stand on, and the family of source tests of this folder (`shared/standInValues.test.ts`) is how
// the other rules of the client run, in `npm test`. No file is excepted: `ALLOWED` names the only places, and the test pins it.

/** The hooks that give a result whose `data` is `undefined` before the answer. */
const HOOKS = ['useQuery', 'useQueries', 'useInfiniteQuery'] as const
/** The places that may read with the query hooks: the reading type itself, and the module that reads every team of the viewer. */
export const ALLOWED = ['src/shared/reading/', 'src/entities/team/model/useTeams.ts'] as const

export interface RawRead {
  line: number
  /** What was imported by that name: a hook, `*` for the whole module, `import()` for a dynamic import. */
  name: string
}

const lineOf = (text: string, index: number): number => text.slice(0, index).split('\n').length

// An import starts its line (the client's code is formatted that way), which is what keeps one written in a comment (`// import …`, ` * import …`) or in a string out of
// the finding without reading the source as a language. A dynamic `import()` may follow other code on its line, and then the line must not be a comment.
const MODULE_PATTERN = String.raw`['"]@tanstack\/react-query['"]`
const NAMED = new RegExp(String.raw`^[ \t]*(?:import|export)\s*\{([^}]*)\}\s*from\s*${MODULE_PATTERN}`, 'gm')
const WHOLE = new RegExp(String.raw`^[ \t]*import\s*\*\s*as\s+\w+\s+from\s*${MODULE_PATTERN}`, 'gm')
const DYNAMIC = new RegExp(String.raw`^(?![ \t]*(?://|/\*|\*))[^\n]*\bimport\s*\(\s*${MODULE_PATTERN}\s*\)`, 'gm')

/** Every import of the query hooks (named, aliased, re-exported, the whole module, or by `import()`) in a source, with the line it starts on. */
export function rawReads(source: string): RawRead[] {
  const hits: RawRead[] = []
  for (const found of source.matchAll(NAMED)) {
    for (const specifier of (found[1] as string).split(',')) {
      // `useQuery as read` is the hook; `type useQuery` is a type.
      const name = specifier.trim().split(/\s+as\s+/)[0] as string
      if ((HOOKS as readonly string[]).includes(name)) hits.push({ line: lineOf(source, found.index), name })
    }
  }
  for (const found of source.matchAll(WHOLE)) hits.push({ line: lineOf(source, found.index), name: '*' })
  for (const found of source.matchAll(DYNAMIC)) hits.push({ line: lineOf(source, found.index), name: 'import()' })
  return hits.toSorted((a, b) => a.line - b.line)
}

const isAllowed = (file: string): boolean => ALLOWED.some((place) => file === place || (place.endsWith('/') && file.startsWith(place)))

/** What is wrong in a source: each read with a query hook outside the allowed places. `file` is the path from `web/` (`src/…`). */
export function judge(source: string, file: string): string[] {
  if (isAllowed(file)) return []
  return rawReads(source).map((hit) => `${file}:${hit.line} reads with ${hit.name} outside the reading type: read with useRead (src/shared/reading/useRead.ts)`)
}
