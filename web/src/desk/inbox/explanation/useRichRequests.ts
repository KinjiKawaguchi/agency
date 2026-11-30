import { useQuery } from '@tanstack/react-query'
import { useApi } from '../../../api/context'
import { aboutQuery } from '../../../api/queries'

/** Whether the node lists `richRequests`: only then is a request's `explanation` drawn; a node that does not has none to give, and `context` says what the request says. */
export function useRichRequests(): boolean {
  const about = useQuery(aboutQuery(useApi()))
  return about.data?.capabilities.includes('richRequests') === true
}
