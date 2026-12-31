import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { isReportable, REPORTABLE_ROUTES } from './reportable'

const sourcesOf = (dir: string): string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) return sourcesOf(path)
    return /\.tsx?$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name) ? [path] : []
  })

/** Every route template the client names where it makes a call (`at('GET /api/...')`, or a constant that holds one). */
const usedTemplates = (): Set<string> => {
  const found = new Set<string>()
  for (const path of sourcesOf(join(process.cwd(), 'src'))) {
    const source = readFileSync(path, 'utf8')
    for (const match of source.matchAll(/at\(\s*'((?:GET|POST|PUT|DELETE) \/api\/[^']+)'/g)) found.add(match[1] ?? '')
    for (const match of source.matchAll(/const \w+ = '((?:GET|POST|PUT|DELETE) \/api\/[^']+)'/g)) found.add(match[1] ?? '')
  }
  return found
}

/**
 * Routes the client calls that a report may not name, and why. A call of a route that is not in the node's table is not reported (the node would
 * only drop and count it), so each one is a decision, written here, and not a route forgotten.
 */
const NOT_REPORTED: Readonly<Record<string, string>> = {
  'POST /api/telemetry': 'the report itself is never timed',
  'GET /api/page-libs': 'a library of a request’s page, read as bytes; the node’s table of reportable routes is the node’s to extend',
  // The plugins are the owner's alone, and the node's table of reportable routes leaves them out: a sample of one would only be dropped and counted.
  'GET /api/plugins': 'the owner’s alone, and not in the node’s table of reportable routes',
  'POST /api/plugins/{plugin}/on': 'the owner’s alone, and not in the node’s table of reportable routes',
  'POST /api/plugins/{plugin}/off': 'the owner’s alone, and not in the node’s table of reportable routes',
  'GET /api/orgs/{org}/units/{unit}/plugins': 'the owner’s alone, and not in the node’s table of reportable routes',
  'GET /api/orgs/{org}/plugins': 'the owner’s alone, and not in the node’s table of reportable routes',
  'PUT /api/orgs/{org}/units/{unit}/plugins/{plugin}': 'the owner’s alone, and not in the node’s table of reportable routes',
  'DELETE /api/orgs/{org}/units/{unit}/plugins/{plugin}': 'the owner’s alone, and not in the node’s table of reportable routes',
  'GET /api/orgs/{org}/kpi-sources': 'the owner’s alone, and not in the node’s table of reportable routes',
  'GET /api/orgs/{org}/permissions/{kind}/{id}': 'the owner’s alone, and not in the node’s table of reportable routes',
}

describe('the routes the page may name in a report', () => {
  it('has every route template the client calls, but those that are left out here on purpose', () => {
    const unlisted = [...usedTemplates()].filter((route) => !isReportable(route) && NOT_REPORTED[route] === undefined)
    expect(unlisted).toEqual([])
  })

  it('does not leave out a route that the table has, or that the client does not call, so that the list of what is left out stays true', () => {
    const used = usedTemplates()
    const stale = Object.keys(NOT_REPORTED).filter((route) => isReportable(route) || !used.has(route))
    expect(stale).toEqual([])
  })

  it('is the node’s table: methods and `{part}` templates, no path with a value in it', () => {
    expect(REPORTABLE_ROUTES.size).toBeGreaterThan(10)
    for (const route of REPORTABLE_ROUTES) expect(route).toMatch(/^(GET|POST|DELETE) \/api\/[a-z/{}-]+$/)
  })
})
