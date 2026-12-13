// The queries of a page that loads on demand, with the calls they make: both are fetched with the page, not with the script every page loads. A call added to such a page is added here, and the first script does not grow.
import { queryOptions } from '@tanstack/react-query'
import { historyCalls, type HistoryEntry } from '../calls/history'
import type { ApiClient } from '../client'
import { POLL_MS } from '../queries'

/** How many entries of an org's history one read asks for: the node's own default, so a page is what the node gives when asked for none. */
export const HISTORY_PAGE = 200

/** The pages one org's history is read in at most: a node that keeps saying there are more is not read for ever. The Apple app reads as many (`OrgHistoryStore.mostPages`). */
export const HISTORY_MOST_PAGES = 25

/**
 * Every version of an org the node keeps, oldest first as the node gives them: the node pages from the oldest only, so the pages are read one after the other, each after the last version read,
 * until the node says there are no more, a page brings no version after the last one read, or {@link HISTORY_MOST_PAGES} were read. The screen lists them newest first, which needs the newest read.
 */
export const historyQuery = (api: ApiClient, org: string) =>
  queryOptions({
    queryKey: ['history', org],
    queryFn: () => readWholeHistory((after) => api.calls(historyCalls).orgHistory(org, { ...(after === undefined ? {} : { after }), limit: HISTORY_PAGE })),
    staleTime: 2 * POLL_MS,
  })

type ReadPage = (after: number | undefined) => Promise<{ entries: readonly HistoryEntry[]; more?: boolean }>

async function readWholeHistory(readPage: ReadPage): Promise<readonly HistoryEntry[]> {
  const pages: (readonly HistoryEntry[])[] = []
  let after: number | undefined
  for (let read = 0; read < HISTORY_MOST_PAGES; read += 1) {
    const before = after
    const page = await readPage(before)
    const fresh = before === undefined ? page.entries : page.entries.filter((entry) => entry.version > before)
    pages.push(fresh)
    const last = fresh.at(-1)?.version
    if (page.more !== true || last === undefined) break
    after = last
  }
  return pages.flat()
}
