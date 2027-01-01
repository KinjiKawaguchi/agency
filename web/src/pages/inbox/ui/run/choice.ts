import type { Draft } from '@/entities/draft'
import type { DeskItem } from '@/entities/request'
import { isToAnswer } from '../../model/toAnswer'
import { requestWords } from '../../model/requestWords'

/** An answer that was given and is held back: the request as it was read then, and what goes with it. */
export interface Choice {
  key: string
  item: DeskItem
  /** Who gave it: it is signed for that account or not at all. */
  account: string
  /** What is sent: the option, or none for a reply in words, and the words. */
  draft: Draft
  /** The option's words as they were read; none for a reply in words. */
  said: string | undefined
  /** When it was made, from which its time runs. */
  madeAt: number
}

export function choiceOf(item: DeskItem, draft: Draft, account: string): Choice {
  const option = item.request.options.find((one) => one.key === draft.choice)
  return { key: item.key, item, account, draft, said: option?.text, madeAt: Date.now() }
}

/**
 * Whether a held choice may still be signed, now that its time is over: the request has to wait for the viewer still, and to say what it said when they chose. A choice is never signed on words that
 * its maker has not read.
 */
export function standingOf(choice: Choice, items: readonly DeskItem[]): 'same' | 'changed' | 'gone' {
  const now = items.find((item) => item.key === choice.key)
  if (now === undefined || !isToAnswer(now)) return 'gone'
  return requestWords(now.request) === requestWords(choice.item.request) ? 'same' : 'changed'
}
