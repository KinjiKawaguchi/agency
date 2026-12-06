// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import { useApi } from '../api/context'
import { aboutQuery } from '../api/queries'

/** What the node can do for the talk list, as it lists it in `about`: a thing it does not list is not asked of it, and is never an empty answer standing for "not supported". */
export interface TalkCapabilities {
  /** `conversationSearch`: the node searches the names, the teams and the kept entries. */
  canSearch: boolean
  /** `conversationUnread`: the node counts the replies not read and takes the read mark. */
  canCountUnread: boolean
}

export function useTalkCapabilities(): TalkCapabilities {
  const about = useQuery(aboutQuery(useApi()))
  const listed = about.data?.capabilities ?? [] // stand-in-ok(optional): a node whose capabilities are not read yet offers nothing of this until they are
  return { canSearch: listed.includes('conversationSearch'), canCountUnread: listed.includes('conversationUnread') }
}
