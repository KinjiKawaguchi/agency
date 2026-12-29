import { lazy, Suspense, type Ref } from 'react'
import type { Me } from '@/api/clientApi'
import type { SigningState } from '@/device/useDecide'
import { useI18n } from '@/i18n'
import { printable } from '@/shared/printable'
import { askAgain, OnDemandPart } from '@/shared/lib/loading'
import { Sidebar } from '@/shared/sidebar'
import type { Draft } from '@/entities/draft'
import { canDecide, type DeskItem } from '@/entities/request'
import { actionsOf, draftPlaceOf } from '../decide/actions'
import { CannotSignLine, CannotSignMeanwhile } from '../decide/CannotSignLine'
import { CommentsButton } from './CommentsButton'
import { CommentsMissing } from './CommentsMissing'
import type { Conditions } from '../../model/conditions'
import { hasPageIn } from './explanation/hasPage'
import { useRichRequests } from './explanation/useRichRequests'
import { FirstPost } from './FirstPost'
import { commentDrawer } from './parts'
import { placedPostsOf } from './places/posts'
import { RequestDecide } from '../decide/RequestDecide'
import { RequestHead } from './RequestHead'
import { useOpenRequest } from './useOpenRequest'
import { useSendPlaces, type SendPlaces } from './useSendPlaces'
import './item.css'
import './request.css'

export interface InboxItemProps {
  me: Me
  item: DeskItem
  draft: Draft
  signing: SigningState
  /** What narrows the inbox: the team's tag under the title narrows it to this team, and takes that off again. */
  conditions: Conditions
  onConditionsChange: (next: Conditions) => void
  onChange: (change: Partial<Draft>) => void
  onSend: (asComment: boolean) => void
  /** The explanation is not the one the owner was shown (the runtime replaced it): the note says so, and what sends waits until the owner has read it. */
  isHeld: boolean
  onReadExplanation: () => void
  /** Told what the request has in view of what the key that sends would send. */
  sendPlaces: Ref<SendPlaces>
  /** Goes back to the list, where the list and the open request are not side by side (a phone). */
  onBack?: (() => void) | undefined
}

/** The page is loaded when it is drawn: the script every page loads does not carry it. */
const PageMain = lazy(() => askAgain(() => import('./places/PageMain')))

/**
 * One open request. What the author wrote has the room: the request's page, which fills it, or the explanation as it is read. The head over it has the two things that can be done: to comment, in a
 * drawer beside it, and to decide, in a menu. Each comment about a place of the page is a numbered pin there, and the pin and the comment lead to each other.
 */
export function InboxItem({ me, item, draft, signing, conditions, onConditionsChange, onChange, onSend, isHeld, onReadExplanation, sendPlaces, onBack }: InboxItemProps) {
  const { t } = useI18n()
  const { request } = item
  // Stryker disable next-line ConditionalExpression,EqualityOperator: the desk page asks the same question of the same cache for the open request before this is drawn, so the answer is there whether or not this asks
  const isRich = useRichRequests(request.explanation !== undefined)
  const hasPage = isRich && hasPageIn(request.explanation)
  const titleId = `item-title-${item.key}`
  const drawerId = `item-drawer-${item.key}`
  const menuId = `item-decide-${item.key}`
  const { pageLinks, sidebar, isDrawn, setDrawn, isDeciding, setDeciding, marked, setMarked, openComment, showPlace, hasPicked } = useOpenRequest(onChange)
  // The menu lies over the comments on a phone: it goes, so that what the next press sends is seen.
  const openComments = (): void => {
    setDeciding(false)
    setDrawn(true)
  }
  useSendPlaces(sendPlaces, { menuId, drawerId, openMenu: () => setDeciding(true), openComments })
  const links = hasPage ? pageLinks : undefined
  const author = item.drafter?.label ?? printable(request.from)
  const count = request.thread?.length ?? 0 /* stand-in-ok(optional): the node leaves the thread out when a request has none */
  const placed = hasPage ? placedPostsOf(item, me.account.id) : []
  return (
    <article className="inbox-item is-request" aria-labelledby={titleId}>
      <div className="request-mid">
        <RequestHead me={me} item={item} titleId={titleId} conditions={conditions} onConditionsChange={onConditionsChange} isHeld={isHeld} onReadExplanation={onReadExplanation} onBack={onBack}>
          <CommentsButton count={count} canComment={canDecide(item) && actionsOf(item, draft).hasComment} isDrawn={isDrawn} hasDraft={draftPlaceOf(item, draft) === 'comments'} drawerId={drawerId} onPress={() => setDrawn(!isDrawn)} />
          {canDecide(item) ? <RequestDecide id={menuId} item={item} draft={draft} signing={signing} isHeld={isHeld} isOpen={isDeciding} onOpenChange={setDeciding} links={links} onChange={onChange} onSend={onSend} /> : null}
        </RequestHead>
        <CannotSignLine item={item} draft={draft} signing={signing} isDeciding={isDeciding} isDrawn={isDrawn} />
        {hasPage ? (
          <div className="page-pane">
            <Suspense fallback={<p className="muted page-drawing">{t.desk.inbox.explanation.pageDrawing}</p>}>
              <PageMain request={request} author={author} binding={pageLinks.binding} posts={placed} boxes={pageLinks.boxes} marked={marked} onMark={setMarked} onPin={openComment} />
            </Suspense>
          </div>
        ) : (
          <div className="request-scroll pane-scroll">
            <div className="request-body">
              <FirstPost request={request} author={author} />
            </div>
          </div>
        )}
      </div>
      <Sidebar sidebar={sidebar} id={`${drawerId}-side`} folded={null} hasOwnHide>
        {isDrawn ? (
          <OnDemandPart
            source={commentDrawer}
            shape={null}
            around={(standing) =>
              standing === null ? null : (
                <CommentsMissing id={drawerId} onClose={() => setDrawn(false)}>
                  {standing}
                  <CannotSignMeanwhile item={item} draft={draft} signing={signing} place="comments" />
                </CommentsMissing>
              )
            }
          >
            {(CommentDrawer) => (
              <CommentDrawer id={drawerId} item={item} viewerId={me.account.id} draft={draft} signing={signing} isHeld={isHeld} links={links} placed={placed} marked={marked} onMark={setMarked} onShow={showPlace} onChange={onChange} onSend={onSend} onClose={() => setDrawn(false)} isFocused={hasPicked} />
            )}
          </OnDemandPart>
        ) : null}
      </Sidebar>
    </article>
  )
}
