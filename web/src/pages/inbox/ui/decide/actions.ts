import type { Draft } from '@/entities/draft'
import type { DeskItem } from '@/entities/request'
import { charactersOver } from '@/shared/messageText'
import { isRepliedTo } from '../../model/kinds'
import { sentTextOf } from '../../model/placedComment'

export const optionOf = (item: DeskItem, draft: Draft) => item.request.options.find((option) => option.key === draft.choice)
/** A send control can supply the words shown at the press, including a dictation preview. */
export type SendRequest = (asComment: boolean, shownText?: string) => void

export const sendButtonOf = (composer: ParentNode): HTMLButtonElement | null =>
  composer.querySelector<HTMLButtonElement>('button[data-inbox-send]')

/** Where a draft that is not sent waits: the place of the button that would send it. Nothing written and nothing picked is no draft. */
export function draftPlaceOf(item: DeskItem, draft: Draft): 'menu' | 'comments' | undefined {
  if (draft.text.trim() === '' && optionOf(item, draft) === undefined) return undefined
  return actionsOf(item, draft).keySends === 'comment' ? 'comments' : 'menu'
}

/** What the buttons of the box offer for a request, from its kind and what the viewer has picked and written. */
export function actionsOf(item: DeskItem, draft: Draft): { primary: 'decide' | 'reply'; isPrimaryReady: boolean; hasComment: boolean; isCommentReady: boolean; keySends: 'primary' | 'comment' } {
  const hasOptions = item.request.options.length > 0
  const isQuestion = isRepliedTo(item.request.kind)
  // What is written goes to the node as one text, with a decision or alone, the line of its place included: past the node's limit it cannot be sent either way.
  const over = charactersOver(sentTextOf(draft))
  const hasText = draft.text.trim() !== '' && over === 0
  const hasChoice = optionOf(item, draft) !== undefined
  return {
    primary: isQuestion ? 'reply' : 'decide',
    // A decision on a request with options needs one picked; a reply is a pick or words; a request with no options is answered with words.
    isPrimaryReady: over === 0 && (isQuestion ? hasChoice || hasText : hasOptions ? hasChoice : hasText),
    // A comment decides nothing: it is a second way to send what was written, on a request that has options and asks for a decision.
    hasComment: !isQuestion && hasOptions,
    isCommentReady: hasText,
    // What Cmd or Ctrl and Enter sends, as the button that says so would: words with no option picked, where a comment can be sent, are a comment; anything else is the
    // main button's. Each sends only when its button is ready.
    keySends: !isQuestion && hasOptions && !hasChoice ? 'comment' : 'primary',
  }
}
