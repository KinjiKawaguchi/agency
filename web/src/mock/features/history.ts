// The mock node's `GET /api/orgs/{org}/history`: a history of a given length, paged as the node pages it. The node's own sample
// (`testdata/history.sample.json`) is what a short one looks like; a long one is made of its entries repeated under version numbers that go on, so that
// a screen is drawn against several pages. `after` keeps only the versions above it, and `limit` (1 to 1000, default 200) cuts the answer, with `more`
// when entries after the last one were left out. A bad `limit` or `after` is 400, as it is on the node.
import sample from '../../../../testdata/history.sample.json' with { type: 'json' }
import type { HistoryEntry, OrgHistory } from '../../api/clientApi.ts'
import { ORG_DEFINITION } from '../fixtures.ts'
import { failure, json, type MockFeature } from './feature.ts'

export interface HistoryOptions {
  /** A node that serves the org's change history to its owner and lists the `history` capability: the number of versions the org has; otherwise the route answers 404. */
  history?: number
}

const PATH = /^\/api\/orgs\/([^/]+)\/history$/

const DEFAULT_LIMIT = 200
const MOST_LIMIT = 1000

/** When the last version of the sample was signed; those made after it follow it, a few hours apart, so that the days stand in order. */
const LAST_KNOWN = Date.parse('2026-11-26T09:30:00Z')
const HOURS_BETWEEN = 3

/** The org's history of `length` versions: the sample's, then more like its kept versions, oldest first. */
export function historyOf(length: number): readonly HistoryEntry[] {
  const known = sample.entries as readonly HistoryEntry[]
  return Array.from({ length }, (_none, index): HistoryEntry => {
    const version = index + 1
    const shown = known[index]
    if (shown !== undefined) return shown
    const at = new Date(LAST_KNOWN + (version - known.length) * HOURS_BETWEEN * 3_600_000).toISOString().replace('.000Z', 'Z')
    return { version, at, signature: 'valid', signedBy: 'root key 3f9c-a1b2-77d0-e4c5', signer: { key: 'root', member: 'alice', name: 'Alice' }, follows: true, changes: [`add member m${version} ("Member ${version}")`], changeDetails: [{ kind: 'added', about: 'member', id: `m${version}`, name: `Member ${version}`, saysAll: true }], isKept: true }
  })
}

const wholeNumber = (value: string | null, least: number, most: number): number | undefined | 'bad' => {
  if (value === null) return undefined
  const parsed = Number(value)
  return Number.isInteger(parsed) && parsed >= least && parsed <= most ? parsed : 'bad'
}

/** The page of `entries` that `url`'s query asks for, or the reason it is refused. */
export function pageOf(entries: readonly HistoryEntry[], url: URL): OrgHistory | { refused: string } {
  const limit = wholeNumber(url.searchParams.get('limit'), 1, MOST_LIMIT)
  const after = wholeNumber(url.searchParams.get('after'), 0, Number.MAX_SAFE_INTEGER)
  if (limit === 'bad') return { refused: 'limit must be a number from 1 to 1000.' }
  if (after === 'bad') return { refused: 'after must be a version number.' }
  const later = entries.filter((entry) => entry.version > (after ?? 0))
  const page = later.slice(0, limit ?? DEFAULT_LIMIT)
  return { entries: [...page], ...(page.length < later.length ? { more: true } : {}) }
}

export const historyFeature: MockFeature<HistoryOptions, HistoryOptions> = {
  capability: 'history',
  select: ({ history: versions }) =>
    versions === undefined
      ? undefined
      : (request, url) => {
          const matched = PATH.exec(url.pathname)
          if (matched === null || request.method !== 'GET') return undefined
          if (matched[1] !== ORG_DEFINITION.org) return failure(404, 'No such organization.')
          const page = pageOf(historyOf(versions), url)
          return 'refused' in page ? failure(400, page.refused) : json(page)
        },
  isOwnerRoute: (pathname) => PATH.test(pathname),
  fromQuery: (query) => {
    const length = Number(query?.get('history'))
    return Number.isInteger(length) && length > 0 ? { history: length } : {}
  },
  /** How many versions the org has. */
  toQuery: ({ history }) => (history === undefined ? [] : [['history', String(history)]]),
}
