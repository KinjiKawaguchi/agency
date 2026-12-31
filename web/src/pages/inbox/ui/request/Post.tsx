import '@/i18n/areas/openRequest'
import type { ReactNode } from 'react'
import type { TeamRequest } from '@/api/teamview'
import { useI18n } from '@/i18n'
import type { Place } from '@/shared/lib/placeId'
import { MessageRow, OthersWords, OwnWords } from '@/shared/ui/message-row'
import { placedOf } from '../../model/placedComment'
import { AboutPlace, AboutWhat } from './AboutWhat'
import { commentId, type PlacedPost } from './places/posts'
import { useQuotedWords, type QuotedBody } from './useQuotedWords'

interface PostProps {
  message: NonNullable<TeamRequest['thread']>[number]
  isMine: boolean
  /** Whoever wrote it, as the name that leads to their card. */
  who: ReactNode
  /** The words of the option it chose, where it chose one. */
  chosen: string | undefined
  /** Its pin on the page, when it is about a place there. */
  pinned: PlacedPost | undefined
  isMarked: boolean
  onMark: ((key: string | undefined) => void) | undefined
  places: readonly Place[] | undefined
  onShow: ((place: string) => void) | undefined
  quotedBody: QuotedBody | undefined
}

/** One comment or reply of a request: drawn as a message of the chat is, with what it is about on the line over it. */
export function Post({ message, isMine, who, chosen, pinned, isMarked, onMark, places, onShow, quotedBody }: PostProps) {
  const { t, fmt } = useI18n()
  const { place, body } = placedOf(message.text)
  const quoted = useQuotedWords(body, place === undefined ? quotedBody : undefined)
  const text = quoted === undefined ? body : quoted.rest
  const about = place !== undefined ? <AboutPlace place={place} places={places} onShow={onShow} /> : quoted === undefined ? undefined : <AboutWhat words={quoted.words} title={t.openRequest.showWords} onPress={quoted.show} />
  return (
    <li
      id={pinned === undefined ? undefined : commentId(pinned.number)}
      className={`inbox-post${message.by === undefined ? '' : ' is-owner'}${isMine ? ' is-mine' : ''}${isMarked ? ' is-marked' : ''}`}
      onPointerEnter={pinned === undefined ? undefined : () => onMark?.(pinned.key)}
      onPointerLeave={pinned === undefined ? undefined : () => onMark?.(undefined)}
    >
      <MessageRow
        isMine={isMine}
        isHeadSeen
        who={who}
        facts={
          <>
            {chosen === undefined ? null : <span>{t.desk.inbox.thread.chose(chosen)}</span>}
            <time dateTime={message.at}>{fmt.relative(message.at, t.time.justNow)}</time>
          </>
        }
        beside={about}
      >
        {text === '' ? null : isMine ? <OwnWords text={text} /> : <OthersWords>{text}</OthersWords>}
      </MessageRow>
    </li>
  )
}
