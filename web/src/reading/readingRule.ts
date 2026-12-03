// The rule that keeps a screen's reads from skipping the reading type (#1733): a file under `web/src` does not import `useQuery`, `useQueries` or `useInfiniteQuery`
// from `@tanstack/react-query` (those results hold `data` that is `undefined` while loading and while failed, and a count or an empty line drawn from it says "none"
// for a read that has not finished). A screen reads with `useRead` (src/reading/useRead.ts), whose result is a `Reading`. It is plain text work, not a linter: the web
// client's TypeScript 7 has no compiler API for typescript-eslint to stand on, and the family of source tests of this folder (`shared/standInValues.test.ts`) is how
// the other rules of the client run, in `npm test`.
//
// A file that is not yet moved carries a dated exception on the line of its import or the line before:
//   // reading-exception(2027-01-31, #1733): <why>
// An exception past its date is a failure, so is one with nothing under it, and one that does not name a date and an issue is no exception. The date may not be later than
// `LATEST_EXCEPTION_DATE` and the issue is `EXCEPTION_ISSUE`: a new read cannot buy time with a far date, and the one way to move either is a change of these two lines in a
// pull request that its reviewers see. `ALLOWED` is pinned the same way by the test.

/** The hooks that give a result whose `data` is `undefined` before the answer. */
const HOOKS = ['useQuery', 'useQueries', 'useInfiniteQuery'] as const
/** The latest day an exception may end on, and the issue it names: the move of every screen to the reading type is that issue. */
export const LATEST_EXCEPTION_DATE = '2027-01-31'
export const EXCEPTION_ISSUE = 1733

/** The places that may read with the query hooks: the reading type itself, and the module that defines the app's queries. */
export const ALLOWED = ['src/reading/', 'src/api/queries.ts'] as const

export interface RawRead {
  line: number
  /** What was imported by that name: a hook, `*` for the whole module, `import()` for a dynamic import. */
  name: string
}

export interface Exception {
  line: number
  date: string
  issue: number
  why: string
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

const MARKER = /(?:\/\/|\/\*)\s*reading-exception\((\d{4}-\d{2}-\d{2}),\s*#(\d+)\):\s*(.*\S)/

/** The exceptions a source names: a comment with a date, an issue and a reason. */
export function exceptionsOf(source: string): Exception[] {
  return source.split('\n').flatMap((text, index): Exception[] => {
    const found = MARKER.exec(text)
    return found === null ? [] : [{ line: index + 1, date: found[1] as string, issue: Number(found[2]), why: found[3] as string }]
  })
}

const isAllowed = (file: string): boolean => ALLOWED.some((place) => file === place || (place.endsWith('/') && file.startsWith(place)))

/**
 * What is wrong in a source: a read with a query hook that no exception covers, an exception past its date, an exception with nothing under it. `file` is the path from
 * `web/` (`src/…`), and `today` is the day an exception is judged on.
 */
export function judge(source: string, file: string, today: Date): string[] {
  if (isAllowed(file)) return []
  const hits = rawReads(source)
  const exceptions = exceptionsOf(source)
  const covers = (exception: Exception, hit: RawRead): boolean => exception.line === hit.line || exception.line === hit.line - 1
  const problems: string[] = []
  for (const hit of hits) {
    const covering = exceptions.find((exception) => covers(exception, hit))
    if (covering === undefined) problems.push(`${file}:${hit.line} reads with ${hit.name} outside the reading type: read with useRead (src/reading/useRead.ts), or name a dated exception`)
    else if (covering.issue !== EXCEPTION_ISSUE) problems.push(`${file}:${covering.line} an exception names #${EXCEPTION_ISSUE}, not #${covering.issue}`)
    else if (covering.date > LATEST_EXCEPTION_DATE) problems.push(`${file}:${covering.line} an exception may not end after ${LATEST_EXCEPTION_DATE}, not on ${covering.date}`)
    else if (covering.date < today.toISOString().slice(0, 10)) problems.push(`${file}:${covering.line} the exception for #${covering.issue} ended on ${covering.date}: move the read to useRead`)
  }
  for (const exception of exceptions) {
    if (!hits.some((hit) => covers(exception, hit))) problems.push(`${file}:${exception.line} an exception with nothing under it: it names no read of a query hook on its line or the next`)
  }
  return problems
}
