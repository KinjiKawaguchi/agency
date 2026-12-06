import { completeOf } from '../../../reading/reading'
import { useCapability } from '../../../reading/useCapability'

/**
 * Whether the node lists `richRequests`: only then is a request's `explanation` drawn; a node that does not has none to give, and `context` says what the request says. The node is
 * asked only for a request that has an explanation, since for any other it makes no difference what the node lists.
 */
export function useRichRequests(hasExplanation: boolean): boolean {
  return completeOf(useCapability('richRequests', { enabled: hasExplanation })) === true
}
