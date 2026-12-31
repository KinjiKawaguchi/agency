import { canDecide, isWaiting, type DeskItem } from '@/entities/request'

/** Whether a request waits for the viewer now: it is theirs to decide, and they have neither put it off nor are in talk about it. */
export const isToAnswer = (item: DeskItem): boolean => canDecide(item) && isWaiting(item)
