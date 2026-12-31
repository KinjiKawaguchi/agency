import { useEffect, useState } from 'react'
import type { ConversationAnswer } from '@/api/conversationAnswers'
import { useTalkCapabilities } from '@/entities/conversation'
import type { KeptMessage } from '@/entities/outbox'
import { useOnScreen } from '../model/useOnScreen'
import { useReadMark } from '../model/useReadMark'
import { Thread, type Opening } from './Thread'

interface Props {
  place: { org: string; team: string; talkWith: string }
  conversation: ConversationAnswer
  opening: Opening
  kept: readonly KeptMessage[]
  /** Told once the earlier entries are drawn too: the owner may now be far from the end without having scrolled. */
  onShownAll: () => void
}

/**
 * The thread of one chat, with what belongs to that chat alone: how much of it is folded, and whether its end has been on the screen. It is given a key of the chat, so
 * that the next chat starts with its own: a count of folded entries kept from a long chat would fold away all of a short one, and mark it read unseen.
 */
export function ChatThread({ place, conversation, opening, kept, onShownAll }: Props) {
  const [isAllShown, setIsAllShown] = useState(false)
  useEffect(() => {
    if (!isAllShown) return
    // In the next frame, after the move to the first entry where that was asked.
    const frame = requestAnimationFrame(onShownAll)
    return () => cancelAnimationFrame(frame)
  }, [isAllShown, onShownAll])
  // The newest entry of the conversation that the node holds, once it has been on the screen, is what the owner has read: the node counts the replies after it, and keeps the mark for every client.
  const [end, setEnd] = useState<HTMLLIElement | null>(null)
  const { canCountUnread } = useTalkCapabilities()
  const isEndOnScreen = useOnScreen(end)
  // Only the open conversation is marked, and only once its thread is drawn: entries the node holds while the team's node has not been read are shown as a skeleton, and a skeleton is not seen.
  useReadMark({ place, newest: conversation.entries.at(-1)?.id, isOnScreen: isEndOnScreen && conversation.readAt !== undefined, isOffered: canCountUnread })
  return <Thread conversation={conversation} opening={opening} kept={kept} isAllShown={isAllShown} onShowAll={() => setIsAllShown(true)} onEnd={setEnd} />
}
