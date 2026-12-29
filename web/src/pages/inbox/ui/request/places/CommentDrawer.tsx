import '@/i18n/areas/pagePlaces'
import { useRef, type ReactNode } from 'react'
import type { SigningState } from '@/device/useDecide'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { useReserveBottom } from '@/shared/reservedBottom'
import type { Draft } from '@/entities/draft'
import { canDecide, type DeskItem } from '@/entities/request'
import { actionsOf } from '../../decide/actions'
import { Feed } from '../Feed'
import type { QuotedBody } from '../PostText'
import { CommentComposer } from '../../decide/CommentComposer'
import { PlacePicker } from '../../decide/PlacePicker'
import type { PlacedPost } from './posts'
import type { PageLinks } from '../../../model/pageLinks'
import { useNewestInView } from './useNewestInView'
import './drawer.css'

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
  onMark: (key: string | undefined) => void
  /** Shows a place in the page. */
  onShow: (place: string) => void
  /** The request's own text, when it has no page: a comment may quote words of it. */
  quotedBody: QuotedBody | undefined
  onChange: (change: Partial<Draft>) => void
  onSend: (asComment: boolean) => void
  onClose: () => void
  /** How many times the box to write was asked for by what a comment is about; each takes the focus to it. */
  focusAsked: number
}

/**
 * The comments of the open request, at its right (over it, on a phone): what was said of it, oldest first, and the box to write one more. It opens at the newest. Nothing here decides. Beside a request's page the list
 * begins with the rest of its explanation, for the page has the room of the request.
 */
export default function CommentDrawer({ id, item, viewerId, draft, signing, isHeld, links, placed, marked, onMark, onShow, quotedBody, onChange, onSend, onClose, focusAsked }: CommentDrawerProps) {
  const { t } = useI18n()
  const words = t.pagePlaces
  const hasPage = links !== undefined
  const count = item.request.thread?.length ?? 0 /* stand-in-ok(optional): the node leaves the thread out when a request has none */
  const isEmpty = count === 0
  const { list, onScroll } = useNewestInView(count, item.request.thread?.at(-1)?.by === viewerId, marked !== undefined)
  return (
    <aside id={id} className="page-drawer" aria-label={words.drawer}>
      <div className="page-drawer-head">
        <h3>{words.drawer}</h3>
        <IconButton icon="close" className="request-icon is-quiet" label={words.close} onClick={onClose} />
      </div>
      <div className="page-drawer-body" ref={list} onScroll={onScroll}>
        {isEmpty && !hasPage ? null : <Feed item={item} viewerId={viewerId} places={links?.places} onShow={links?.canPickInPage === true ? onShow : undefined} quotedBody={quotedBody} isPageApart={hasPage} hasFirst={hasPage} placed={placed} marked={marked} onMark={onMark} />}
        {isEmpty ? <p className="page-empty">{words.noComments}</p> : null}
      </div>
      {!canDecide(item) || !actionsOf(item, draft).hasComment ? null : (
        <DrawerFoot>
          {links === undefined ? null : <PlacePicker links={links} place={draft.place} onChange={(place) => onChange({ place })} id={`${id}-place`} />}
          <CommentComposer item={item} draft={draft} signing={signing} isHeld={isHeld} onChange={onChange} onSend={onSend} id={`${id}-words`} focusAsked={focusAsked} />
        </DrawerFoot>
      )}
    </aside>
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
