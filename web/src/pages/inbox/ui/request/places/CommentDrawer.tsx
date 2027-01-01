import '@/i18n/areas/pagePlaces'
import '@/i18n/areas/requestText'
import { useRef, type ReactNode } from 'react'
import type { SigningState } from '@/entities/device-key'
import { useI18n } from '@/i18n'
import { useReserveBottom } from '@/shared/reservedBottom'
import { Info } from '@/shared/ui/info'
import type { Draft } from '@/entities/draft'
import { canDecide, type DeskItem } from '@/entities/request'
import { actionsOf, type SendRequest } from '../../decide/actions'
import { Feed } from '../Feed'
import type { QuotedBody } from '../useQuotedWords'
import { CommentComposer } from '../../decide/CommentComposer'
import { PlacePicker } from '../../decide/PlacePicker'
import type { PlacedPost } from './posts'
import type { PageLinks } from '../../../model/pageLinks'
import { useAreWordsRefused } from '../../../model/useAreWordsRefused'
import { DrawerFrame } from './DrawerFrame'

interface CommentDrawerProps {
  id: string
  item: DeskItem
  viewerId: string
  draft: Draft
  signing: SigningState
  isHeld: boolean
  /** The request's page, when it has one: a comment may be about a place of it. */
  links: PageLinks | undefined
  placed: readonly PlacedPost[]
  /** The comment whose pin was pressed or is pointed at. */
  marked: string | undefined
  /** The section whose comments were opened from its pin. */
  markedPlace: string | undefined
  onMark: (key: string | undefined) => void
  /** Shows a place in the page. */
  onShow: (place: string) => void
  /** The request's own text, when it has no page: a comment may quote words of it. */
  quotedBody: QuotedBody | undefined
  onChange: (change: Partial<Draft>) => void
  onSend: SendRequest
  onClose: () => void
  /** How many times the box to write was asked for by what a comment is about; each takes the focus to it. */
  focusAsked: number
  /** The draft is being written beside a section of the page. */
  isComposingAtPlace: boolean
}

/**
 * The comments of the open request, at its right (over it, on a phone): what was said of it, oldest first, and the box to write one more. It opens at the newest. Nothing here decides. Beside a request's page the list
 * begins with the rest of its explanation, for the page has the room of the request.
 */
export default function CommentDrawer({ id, item, viewerId, draft, signing, isHeld, links, placed, marked, markedPlace, onMark, onShow, quotedBody, onChange, onSend, onClose, focusAsked, isComposingAtPlace }: CommentDrawerProps) {
  const { t } = useI18n()
  const areWordsRefused = useAreWordsRefused(item.view.org, item.view.team)
  const hasPage = links !== undefined
  const count = item.request.thread?.length ?? 0 /* stand-in-ok(optional): the node leaves the thread out when a request has none */
  const foot =
    isComposingAtPlace || !canDecide(item) || !actionsOf(item, draft).hasComment ? null : (
      <DrawerFoot>
        {links === undefined ? null : <PlacePicker links={links} place={draft.place} onChange={(place) => onChange({ place })} id={`${id}-place`} isDrawer />}
        <CommentComposer item={item} draft={draft} signing={signing} isHeld={isHeld} onChange={onChange} onSend={onSend} id={`${id}-words`} focusAsked={focusAsked} areWordsRefused={areWordsRefused} />
      </DrawerFoot>
    )
  const about = foot === null ? null : <Info label={t.pagePlaces.commentCustody}>{t.requestText.box.wordsCustody}</Info>
  return (
    <DrawerFrame id={id} count={count} isNewestMine={item.request.thread?.at(-1)?.by === viewerId} hasMarked={marked !== undefined} onClose={onClose} about={about} foot={foot}>
      {count === 0 && !hasPage ? null : <Feed item={item} viewerId={viewerId} places={links?.places} onShow={links?.canPickInPage === true ? onShow : undefined} quotedBody={quotedBody} isPageApart={hasPage} hasFirst={hasPage} placed={placed} marked={marked} markedPlace={markedPlace} onMark={onMark} />}
    </DrawerFrame>
  )
}

/** The foot of the drawer, where a comment is written. What floats over the page (the talk window) keeps above it. */
function DrawerFoot({ children }: { children: ReactNode }) {
  const foot = useRef<HTMLDivElement>(null)
  useReserveBottom(foot)
  return (
    <div className="page-drawer-foot" ref={foot}>
      {children}
    </div>
  )
}
