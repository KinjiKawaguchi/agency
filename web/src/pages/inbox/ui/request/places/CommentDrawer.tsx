import '@/i18n/areas/pagePlaces'
import { useRef, type ReactNode } from 'react'
import type { SigningState } from '@/device/useDecide'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { useReserveBottom } from '@/shared/reservedBottom'
import type { Draft } from '@/entities/draft'
import { canDecide, type DeskItem } from '@/entities/request'
import { actionsOf } from '../../decide/actions'
import { Feed } from '../Feed'
import { CommentComposer } from '../../decide/CommentComposer'
import { PlacePicker } from '../../decide/PlacePicker'
import type { PlacedPost } from './posts'
import type { PageLinks } from '../../../model/pageLinks'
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
  onChange: (change: Partial<Draft>) => void
  onSend: (asComment: boolean) => void
  onClose: () => void
  /** The box to write takes the focus: after a place was picked in the page. */
  isFocused: boolean
}

/**
 * The comments of the open request, at its right (over it, on a phone): what was said of it, newest first, and the box to write one more. Nothing here decides. Beside a request's page the list ends
 * with the rest of its explanation, for the page has the room of the request.
 */
export default function CommentDrawer({ id, item, viewerId, draft, signing, isHeld, links, placed, marked, onMark, onShow, onChange, onSend, onClose, isFocused }: CommentDrawerProps) {
  const { t } = useI18n()
  const words = t.pagePlaces
  const hasPage = links !== undefined
  const isEmpty = (item.request.thread?.length ?? 0) /* stand-in-ok(optional): the node leaves the thread out when a request has none */ === 0
  return (
    <aside id={id} className="page-drawer" aria-label={words.drawer}>
      <div className="page-drawer-head">
        <h3>
          <Icon name="chat" />
          {words.drawer}
        </h3>
        <IconButton icon="close" className="request-icon is-quiet" label={words.close} onClick={onClose} />
      </div>
      <div className="page-drawer-body">
        {isEmpty ? (
          <div className="page-empty">
            <Icon name="chat" />
            <p>{words.noComments}</p>
          </div>
        ) : null}
        {isEmpty && !hasPage ? null : <Feed item={item} viewerId={viewerId} places={links?.places} onShow={links?.canPickInPage === true ? onShow : undefined} isPageApart={hasPage} hasFirst={hasPage} placed={placed} marked={marked} onMark={onMark} />}
      </div>
      {!canDecide(item) || !actionsOf(item, draft).hasComment ? null : (
        <DrawerFoot>
          {links === undefined ? null : <PlacePicker links={links} place={draft.place} onChange={(place) => onChange({ place })} id={`${id}-place`} />}
          <CommentComposer item={item} draft={draft} signing={signing} isHeld={isHeld} onChange={onChange} onSend={onSend} id={`${id}-words`} isFocused={isFocused} />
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
