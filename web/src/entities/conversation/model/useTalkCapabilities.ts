import { completeOf } from '@/reading/reading'
import { useCapability } from '@/reading/useCapability'

/** What the node can do for the talk list, as it lists it in `about`: a thing it does not list is not asked of it, and is never an empty answer standing for "not supported". */
export interface TalkCapabilities {
  /** `conversationSearch`: the node searches the names, the teams and the kept entries. */
  canSearch: boolean
  /** `conversationUnread`: the node counts the replies not read and takes the read mark. */
  canCountUnread: boolean
}

/** A screen that does not yet know whether it may ask the node anything (`enabled: false`) asks nothing, and takes what was already read. */
export function useTalkCapabilities(options: { enabled?: boolean } = {}): TalkCapabilities {
  // A node that has not yet said what it lists, or could not, offers nothing of this: only an answer that lists a thing offers it.
  return { canSearch: completeOf(useCapability('conversationSearch', options)) === true, canCountUnread: completeOf(useCapability('conversationUnread', options)) === true }
}
