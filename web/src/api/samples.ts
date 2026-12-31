// How long one of the page's own calls to its home node took: a route template (never a path with an org or a team in it), the class of the answer, and the milliseconds
// a person waited. `src/app/telemetry/` keeps them until the next report.

export type SampleStatus = '2xx' | '3xx' | '4xx' | '5xx' | 'network'

/** One call: the node's route template (`GET /api/orgs/{org}/teams/{team}/view`), how it ended, and how long it took in whole milliseconds. */
export interface Sample {
  route: string
  status: SampleStatus
  ms: number
}

/** The last bucket of the node's histogram starts after this: a longer call is all the same to it. */
const LONGEST_MS = 30_001

/** The class of an HTTP status; a status outside 200 to 599 is not an answer of the node. */
export function statusOf(httpStatus: number): SampleStatus | undefined {
  if (httpStatus >= 200 && httpStatus < 300) return '2xx'
  if (httpStatus >= 300 && httpStatus < 400) return '3xx'
  if (httpStatus >= 400 && httpStatus < 500) return '4xx'
  if (httpStatus >= 500 && httpStatus < 600) return '5xx'
  return undefined
}

/** Whole milliseconds, never negative, and no more than the node tells apart. */
export const wholeMs = (ms: number): number => Math.min(LONGEST_MS, Math.max(0, Math.round(ms)))
