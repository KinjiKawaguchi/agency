// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import { useApi } from '../../../api/context'
import { aboutQuery } from '../../../api/queries'

/**
 * Whether the node lists `richRequests`: only then is a request's `explanation` drawn; a node that does not has none to give, and `context` says what the request says. The node is
 * asked only for a request that has an explanation, since for any other it makes no difference what the node lists.
 */
export function useRichRequests(hasExplanation: boolean): boolean {
  const about = useQuery({ ...aboutQuery(useApi()), enabled: hasExplanation })
  return about.data?.capabilities.includes('richRequests') === true
}
