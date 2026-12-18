import type { Explanation } from '../../../api/teamview'

// Whether an open request is laid out around its page, decided before the explanation's reader (model.ts) is loaded: the script every page loads carries this and not the reader. It is the reader's
// rule for a page (`pageOf`): a page has words to stand in for it, and a test holds the two to the same answer.

const isRecord = (value: unknown): value is Readonly<Record<string, unknown>> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** Whether an explanation has a page that can be drawn or told in words: then the page takes the open request's main area. */
export function hasPageIn(explanation: Explanation | undefined): boolean {
  if (!isRecord(explanation)) return false
  const page = (explanation as Readonly<Record<string, unknown>>)['page']
  if (!isRecord(page)) return false
  const fallback = page['fallback']
  return typeof fallback === 'string' && fallback.trim() !== ''
}
