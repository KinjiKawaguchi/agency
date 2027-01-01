import type { DeskItem } from '@/entities/request'
import { requestWords } from '../../../model/requestWords'
import { useExplanationWatch, type ExplanationWatching, type Watches } from './useExplanationWatch'
import { useRichRequests } from './useRichRequests'

/**
 * Whether the open request still says what the viewer was shown. A change of any of its words holds what sends until they have read it, wherever they answer: on the request itself, beside another
 * page, or one by one.
 */
export function useShownRequest(watches: Watches, item: DeskItem | undefined): ExplanationWatching {
  // Stryker disable next-line ConditionalExpression: the open request's own view (`InboxItem`) and its first post ask the same question of the same cache, so the answer is there whether or not this page asks
  const isRich = useRichRequests(item?.request.explanation !== undefined)
  return useExplanationWatch(watches, `${item?.key}|${isRich}`, item === undefined ? 'null' : requestWords(item.request, isRich))
}
