import { QueryClient } from '@tanstack/react-query'
import type { ApiClient } from '../client'
import type { HistoryEntry } from '../calls/history'
import { POLL_MS } from '../queries'
import { HISTORY_MOST_PAGES, HISTORY_PAGE, historyQuery } from './history'

// The whole history of an org, read page by page from the oldest: each read asks for the versions after the last one read, and the reading stops at the node's word, at a page with nothing new, or at the most pages.

interface Page {
  versions: readonly number[]
  more?: boolean
}

const entryOf = (version: number): HistoryEntry => ({ version, isKept: true, changes: [] })

/** A node that answers the reads one after the other as `pages` say, and fails a read past them, so that a reading that does not stop fails instead of running on. */
function node(pages: (read: number) => Page | undefined) {
  const orgHistory = vi.fn(async (_org: string, _page: { after?: number; limit?: number }) => {
    const page = pages(orgHistory.mock.calls.length - 1)
    if (page === undefined) throw new Error('the history was read past its last page')
    return { entries: page.versions.map(entryOf), ...(page.more === undefined ? {} : { more: page.more }) }
  })
  const api = { calls: () => ({ orgHistory }) } as unknown as ApiClient
  const read = async (): Promise<number[]> => {
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
    const entries = await client.fetchQuery(historyQuery(api, 'acme'))
    return entries.map((entry) => entry.version)
  }
  return { read, orgHistory }
}

const listed = (...pages: Page[]) => node((read) => pages[read])
const asked = (orgHistory: ReturnType<typeof node>['orgHistory']) => orgHistory.mock.calls.map(([org, page]) => [org, page])

describe('the whole history of an org', () => {
  it('is one read of the first versions, with no version to start after, when the node has no more', async () => {
    const { read, orgHistory } = listed({ versions: [1, 2, 3] })
    expect(await read()).toEqual([1, 2, 3])
    expect(asked(orgHistory)).toStrictEqual([['acme', { limit: HISTORY_PAGE }]])
  })

  it('asks for the versions after the last one read while the node says there are more, and gives every page in order', async () => {
    const { read, orgHistory } = listed({ versions: [1, 2, 3], more: true }, { versions: [4, 5, 6], more: true }, { versions: [7], more: false })
    expect(await read()).toEqual([1, 2, 3, 4, 5, 6, 7])
    expect(asked(orgHistory)).toStrictEqual([
      ['acme', { limit: HISTORY_PAGE }],
      ['acme', { after: 3, limit: HISTORY_PAGE }],
      ['acme', { after: 6, limit: HISTORY_PAGE }],
    ])
  })

  it('stops when the node does not say there are more, though the page has versions', async () => {
    const { read, orgHistory } = listed({ versions: [1, 2] }, { versions: [3] })
    expect(await read()).toEqual([1, 2])
    expect(orgHistory).toHaveBeenCalledTimes(1)
  })

  it('keeps only the versions after the last one read: a page that repeats or goes back adds nothing of what it repeats', async () => {
    const { read } = listed({ versions: [1, 2, 3], more: true }, { versions: [1, 2, 3, 4, 5] })
    expect(await read()).toEqual([1, 2, 3, 4, 5])
  })

  it('stops at a page that brings no version after the last one read, though the node says there are more', async () => {
    const { read, orgHistory } = listed({ versions: [1, 2], more: true }, { versions: [1, 2], more: true })
    expect(await read()).toEqual([1, 2])
    expect(orgHistory).toHaveBeenCalledTimes(2)
  })

  it('stops at an empty page, though the node says there are more', async () => {
    const { read, orgHistory } = listed({ versions: [], more: true })
    expect(await read()).toEqual([])
    expect(orgHistory).toHaveBeenCalledTimes(1)
  })

  it('reads no more pages than the most, of a node that always says there are more', async () => {
    const { read, orgHistory } = node((index) => (index <= HISTORY_MOST_PAGES ? { versions: [index * 2 + 1, index * 2 + 2], more: true } : undefined))
    const versions = await read()
    expect(orgHistory).toHaveBeenCalledTimes(HISTORY_MOST_PAGES)
    expect(versions).toHaveLength(HISTORY_MOST_PAGES * 2)
    expect(versions.at(-1)).toBe(HISTORY_MOST_PAGES * 2)
  })
})

describe('the query of the history of an org', () => {
  const options = (org: string) => historyQuery({} as ApiClient, org)

  it('is kept under the org it reads, so that the history of another org is another read', () => {
    expect(options('acme').queryKey).toEqual(['history', 'acme'])
    expect(options('other').queryKey).toEqual(['history', 'other'])
  })

  it('is read again only once it is older than two reads of what polls', () => {
    expect(options('acme').staleTime).toBe(2 * POLL_MS)
  })
})
