import { readdirSync, readFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { ALLOWED, judge, rawReads } from './readingRule'

// The rule of the reading type (readingRule.ts): the first part shows it fails on the four reads that were found wrong by eye on 12/03, written as the screens had them;
// the second says what it lets through and what it understands; the third runs it over the source of the client.

const problemsOf = (source: string, file = 'src/screens/Screen.tsx'): string[] => judge(source, file)

describe('the four reads that said "none" for what had not been read', () => {
  it('a list that says there are no requests while the read is loading (#1703)', () => {
    const source = `import { useQuery } from '@tanstack/react-query'
export function Waiting() {
  const { data } = useQuery(waitingQuery())
  return (data ?? []).length === 0 ? <p>No requests</p> : <List items={data} />
}`
    expect(problemsOf(source)).toHaveLength(1)
    expect(problemsOf(source)[0]).toContain('src/screens/Screen.tsx:1 reads with useQuery')
  })

  it('a cut answer of the activity read as nothing, because the hook kept only the events (#1718)', () => {
    const source = `import { useQuery } from '@tanstack/react-query'
import { useApi } from '@/api/context'
export function useTeamEvents(org: string, team: string) {
  const api = useApi()
  return useQuery({ queryKey: ['task-events', org, team], queryFn: async () => (await api.activity(org, team, since)).events })
}`
    expect(problemsOf(source)).toHaveLength(1)
  })

  it('"cannot change" said while the node had not yet told what it takes (#1718)', () => {
    const source = `import { useQuery as useRead } from '@tanstack/react-query'
export function usePrioritySender() {
  const about = useRead(aboutQuery(api))
  const isAvailable = about.data?.capabilities.includes('prioritize') === true
  return { isAvailable }
}`
    expect(problemsOf(source)).toHaveLength(1)
    expect(problemsOf(source)[0]).toContain('reads with useQuery')
  })

  it('teams that were pending or had failed counted as "no tasks" (#1721)', () => {
    const source = `import { useQueries } from '@tanstack/react-query'
export function TasksOfAgent({ teams }: { teams: string[] }) {
  const reads = useQueries({ queries: teams.map((team) => ticketsQuery(api, org, team)) })
  const tasks = reads.flatMap((read) => read.data ?? [])
  return tasks.length === 0 ? <p>No tasks</p> : <TaskList tasks={tasks} />
}`
    expect(problemsOf(source)).toHaveLength(1)
    expect(problemsOf(source)[0]).toContain('reads with useQueries')
  })
})

describe('what the rule finds', () => {
  const found = (source: string) => rawReads(source).map((hit) => `${hit.line}:${hit.name}`)

  it('a hook among other names, aliased, over several lines, re-exported, by the whole module, and by import()', () => {
    expect(found("import { useQueryClient, useQuery } from '@tanstack/react-query'")).toEqual(['1:useQuery'])
    expect(found("import { useQuery as read } from '@tanstack/react-query'")).toEqual(['1:useQuery'])
    expect(found("\nimport {\n  QueryClient,\n  useInfiniteQuery,\n} from '@tanstack/react-query'")).toEqual(['2:useInfiniteQuery'])
    expect(found("export { useQueries } from '@tanstack/react-query'")).toEqual(['1:useQueries'])
    expect(found("import * as rq from '@tanstack/react-query'")).toEqual(['1:*'])
    expect(found("const rq = await import('@tanstack/react-query')")).toEqual(['1:import()'])
    expect(found('import { useQuery } from "@tanstack/react-query"')).toEqual(['1:useQuery'])
  })

  it('every hook of the module that gives a result with data that may be missing, and only those', () => {
    expect(found("import { useQuery, useQueries, useInfiniteQuery } from '@tanstack/react-query'")).toEqual(['1:useQuery', '1:useQueries', '1:useInfiniteQuery'])
  })

  it('not what is read in a way that cannot show none: a suspense read, a type, the client, the options', () => {
    expect(found("import { useSuspenseQuery, useSuspenseQueries } from '@tanstack/react-query'")).toEqual([])
    expect(found("import type { UseQueryResult } from '@tanstack/react-query'")).toEqual([])
    expect(found("import { type UseQueryResult, useQueryClient, queryOptions, QueryClient } from '@tanstack/react-query'")).toEqual([])
    expect(found("import { useQuery } from './elsewhere'")).toEqual([])
  })

  it('not a name in a comment or a string', () => {
    expect(found("// import { useQuery } from '@tanstack/react-query'")).toEqual([])
    expect(found("/* import { useQuery } from '@tanstack/react-query' */ const a = 1")).toEqual([])
    expect(found("const text = \"import { useQuery } from '@tanstack/react-query'\"")).toEqual([])
    expect(found("const url = 'http://example.test' // import { useQuery } from '@tanstack/react-query'")).toEqual([])
  })

  it('in the order of the lines, whichever kind of import each is', () => {
    expect(found("const a = await import('@tanstack/react-query')\nconst b = 1\nimport * as rq from '@tanstack/react-query'\nimport { useQuery } from '@tanstack/react-query'")).toEqual(['1:import()', '3:*', '4:useQuery'])
  })

  it('not an import that is in a comment over several lines, and not one in a trailing comment', () => {
    expect(found("/*\n * import { useQuery } from '@tanstack/react-query'\n */\nconst a = 1")).toEqual([])
    expect(found("const a = 1 // import { useQuery } from '@tanstack/react-query'")).toEqual([])
    expect(found("// const rq = await import('@tanstack/react-query')")).toEqual([])
    expect(found(" * await import('@tanstack/react-query')")).toEqual([])
  })

  it('keeps the line of a read that comes after other lines, and finds an indented one', () => {
    expect(found("/* one\ntwo */\nconst a = `x\ny`\n  import { useQuery } from '@tanstack/react-query'")).toEqual(['5:useQuery'])
    expect(found("const rq = (await import('@tanstack/react-query')).useQuery")).toEqual(['1:import()'])
  })
})

describe('where it does not apply', () => {
  const source = "import { useQuery } from '@tanstack/react-query'"

  it('is exactly these two places: a wider list is a skip, and a change of it shows in this test', () => {
    expect([...ALLOWED]).toEqual(['src/shared/reading/', 'src/entities/team/model/useTeams.ts'])
  })

  it('the reading type itself and the module that reads every team', () => {
    expect(problemsOf(source, 'src/shared/reading/useRead.ts')).toEqual([])
    expect(problemsOf(source, 'src/shared/reading/anything/deeper.ts')).toEqual([])
    expect(problemsOf(source, 'src/entities/team/model/useTeams.ts')).toEqual([])
  })

  it('no other module of the folders around them', () => {
    expect(problemsOf(source, 'src/entities/team/model/useTeams.tsx')).toHaveLength(1)
    expect(problemsOf(source, 'src/entities/team/model/useTeamsOther.ts')).toHaveLength(1)
    expect(problemsOf(source, 'src/shared/readings/useRead.ts')).toHaveLength(1)
  })
})

describe('an exception', () => {
  const read = "import { useQuery } from '@tanstack/react-query'"

  it('is no longer taken: the marker the files carried while they moved covers no read, on its line or the one before', () => {
    expect(problemsOf(`// reading-exception(2027-01-31, #1733): not read through the type yet\n${read}`)).toEqual([
      'src/screens/Screen.tsx:2 reads with useQuery outside the reading type: read with useRead (src/shared/reading/useRead.ts)',
    ])
    expect(problemsOf(`${read} // reading-exception(2027-01-31, #1733): not read through the type yet`)).toHaveLength(1)
  })
})

const SOURCE = join(process.cwd(), 'src')
const SKIPPED_DIRS = new Set(['mock', 'test'])
const isSource = (name: string): boolean => /\.(ts|tsx)$/.test(name) && !/\.test\.(ts|tsx)$/.test(name) && !name.endsWith('.d.ts')
function sources(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    if (entry.isDirectory()) return SKIPPED_DIRS.has(entry.name) ? [] : sources(join(dir, entry.name))
    return isSource(entry.name) ? [join(dir, entry.name)] : []
  })
}

describe('the source of the client', () => {
  it('has no allowed place that gives a query hook to others: a re-export would let a screen import it from there', () => {
    const exportsOfHooks = sources(SOURCE)
      .filter((path) => ALLOWED.some((place) => `src/${relative(SOURCE, path)}`.replaceAll('\\', '/').startsWith(place)))
      .filter((path) => /^\s*export\b[^\n]*\buse(?:Query|Queries|InfiniteQuery)\b|^\s*export\s*\*/m.test(readFileSync(path, 'utf8')))
    expect(exportsOfHooks).toEqual([])
  })

  it('reads inside a screen through the reading type, in every file', () => {
    const problems = sources(SOURCE).flatMap((path) => judge(readFileSync(path, 'utf8'), `src/${relative(SOURCE, path)}`.replaceAll('\\', '/')))
    expect(problems).toEqual([])
  })
})
