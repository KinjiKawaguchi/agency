import '@/i18n/areas/requestText'
import '@/i18n/areas/openRequest'
import { useEffect, useState, type ReactNode, type Ref } from 'react'
import type { Me } from '@/api/clientApi'
import type { SigningState } from '@/entities/device-key'
import { charactersOver } from '@/shared/messageText'
import { useI18n } from '@/i18n'
import { printable } from '@/shared/printable'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'
import { Sidebar } from '@/shared/sidebar'
import { WholeButton, type Whole } from '@/shared/whole'
import type { Draft } from '@/entities/draft'
import { canDecide, type DeskItem } from '@/entities/request'
import { actionsOf, draftPlaceOf, type SendRequest } from '../decide/actions'
import { CommentModeButton } from './CommentModeButton'
import { CannotSignLine, CannotSignMeanwhile } from '../decide/CannotSignLine'
import { CommentsButton } from './CommentsButton'
import { CommentsMissing } from './CommentsMissing'
import { PutOff } from '../put-off/Offer'
import type { PutOffProps } from '../put-off/PutOff'
import { useMarkSeen } from '../put-off/useMarkSeen'
import { HeldCard } from './HeldCard'
import type { Conditions } from '../../model/conditions'
import { sentTextOf } from '../../model/placedComment'
import { hasPageIn } from './explanation/hasPage'
import { useRichRequests } from './explanation/useRichRequests'
import { placedPostsOf } from './places/posts'
import type { PrepareQuote } from './places/PageQuote'
import { RequestedPage } from './places/RequestedPage'
import { withQuote } from './quotes'
import { ConfirmPlace } from '../decide/ConfirmPlace'
import type { ConfirmSendProps } from '../decide/ConfirmSend'
import { RequestDecide } from '../decide/RequestDecide'
import { RequestHead } from './RequestHead'
import { RequestText } from './RequestText'
import type { PageLinks } from '../../model/pageLinks'
import { useOpenRequest } from './useOpenRequest'
import { useWholeTitle } from './useWholeTitle'
import { useSendPlaces, type SendPlaces } from './useSendPlaces'
import './item.css'
import './request.css'
import './requestWhole.css'

/** What else can be done with a request than answer it, for where its foot draws it; and the option that its page recommends. */
export interface DockActs {
  talk: ReactNode
  later: ReactNode
  recommendedByPage: string | undefined
}

export interface InboxItemProps {
  me: Me
  item: DeskItem
  draft: Draft
  signing: SigningState
  /** What narrows the inbox: the team's tag under the title narrows it to this team, and takes that off again. */
  conditions: Conditions
  onConditionsChange: ((next: Conditions) => void) | undefined
  onChange: (change: Partial<Draft>) => void
  onSend: SendRequest
  /** The explanation is not the one the owner was shown (the runtime replaced it): the note says so, and what sends waits until the owner has read it. */
  isHeld: boolean
  onReadExplanation: () => void
  /** Whether the open request has the whole window, kept by the page from one request to the next. */
  whole: Whole
  /** Told what the request has in view of what the key that sends would send. */
  sendPlaces: Ref<SendPlaces>
  /** Opens the next request that waits, from one that was put off; none where none waits. */
  onNext?: (() => void) | undefined
  /** A thread covered by One by one cannot count as read. */
  isCovered?: boolean
  /** Draws what one can answer at the foot of the request, in place of the buttons of its head. */
  dock?: ((acts: DockActs) => ReactNode) | undefined
  /** Told as the request is put off from its foot. */
  onPutOff?: PutOffProps['onPutOff']
  /** Goes back to the list, where the list and the open request are not side by side (a phone). */
  onBack?: (() => void) | undefined
}

export const commentDrawer = onDemand(async () => (await import('./places/CommentDrawer')).default)
const placeComposer = onDemand(async () => (await import('./places/PlaceComposer')).PlaceComposer)

interface TalkProps extends Pick<InboxItemProps, 'item' | 'draft'> {
  open: ReturnType<typeof useOpenRequest>
  links: PageLinks | undefined
  drawerId: string
  canComment: boolean
}

/** The ways to comment: on a part of the page, and beside the request. */
function Talk({ item, draft, open, links, drawerId, canComment, isBesideNote = false }: TalkProps & { /** In the dock, where the button beside it adds a comment to the answer, and the words of a draft are always in sight. */ isBesideNote?: boolean }) {
  const count = item.request.thread?.length ?? 0 /* stand-in-ok(optional): the node leaves the thread out when a request has none */
  return (
    <>
      <CommentsButton count={count} canComment={canComment && !isBesideNote} isDrawn={open.isDrawn} hasDraft={!isBesideNote && draftPlaceOf(item, draft) === 'comments'} drawerId={drawerId} onPress={() => open.setDrawn(!open.isDrawn)} />
      {canComment && links?.canPickInPage === true ? <CommentModeButton isOn={open.isCommentMode} onPress={open.toggleCommentMode} /> : null}
    </>
  )
}

interface ToolsProps extends TalkProps, Pick<InboxItemProps, 'signing' | 'isHeld' | 'onChange' | 'onSend' | 'whole'> {
  menuId: string
  later: Pick<PutOffProps, 'isFollowing' | 'onPutOff'>
}

/** The buttons of the head: the whole window, a comment on a part of the page, the comments, and to decide. */
function Tools({ whole, menuId, later, ...props }: ToolsProps) {
  const { t } = useI18n()
  const text = t.openRequest
  const { item, draft, signing, isHeld, onChange, onSend, open, links } = props
  return (
    <>
      <WholeButton isWhole={whole.whole === 'page'} words={{ enter: text.whole, leave: text.leaveWhole }} className="request-icon is-quiet" onToggle={() => whole.toggle('page')} />
      <PutOff item={item} look="head" {...later} />
      <Talk {...props} />
      {canDecide(item) ? <RequestDecide id={menuId} item={item} draft={draft} signing={signing} isHeld={isHeld} onChange={onChange} onSend={onSend} isOpen={open.isDeciding} onOpenChange={open.setDeciding} links={links} /> : null}
    </>
  )
}

/** A confirmation can only stand while the request it asks about is open. */
export function InboxItem({ confirm, ...props }: InboxItemProps & { confirm?: ConfirmSendProps | null }) {
  return (
    <>
      <InboxDocument {...props} />
      {confirm ? <ConfirmPlace {...confirm} /> : null}
    </>
  )
}

function useDocument({ me, item, draft, onChange, sendPlaces, onNext, isCovered }: InboxItemProps) {
  const { t } = useI18n()
  const { request } = item
  // Stryker disable next-line ConditionalExpression,EqualityOperator: the desk page asks the same question of the same cache for the open request before this is drawn, so the answer is there whether or not this asks
  const isRich = useRichRequests(request.explanation !== undefined)
  const hasPage = isRich && hasPageIn(request.explanation)
  const titleId = `item-title-${item.key}`
  const drawerId = `item-drawer-${item.key}`
  const composerId = `item-compose-${item.key}`
  const bodyId = `item-text-${item.key}`
  const open = useOpenRequest(onChange, draft)
  const { pageLinks, isDrawn, setDrawn } = open
  useMarkSeen(item, isDrawn && !isCovered)
  const isAtPlace = !isCovered && hasPage && pageLinks.canPickInPage && open.commentPlace !== undefined && open.commentPlace === draft.place?.id
  const menuId = `item-decide-${item.key}`
  // The menu lies over the comments on a phone: it goes, so that what the next press sends is seen.
  const openComments = (): void => {
    open.setDeciding(false)
    setDrawn(true)
  }
  useSendPlaces(sendPlaces, { menuId, drawerId: isAtPlace ? composerId : drawerId, isQuoteOnly: open.isQuoteOnly, openMenu: () => open.setDeciding(true), openComments })
  const links = hasPage ? pageLinks : undefined
  const author = item.drafter?.label ?? printable(request.from)
  const canComment = canDecide(item) && actionsOf(item, draft).hasComment
  // It is the team's turn once it has a comment: the button that ends the mode goes then, and the mode with it.
  const isStranded = open.isCommentMode && !canComment
  const { leaveCommentMode } = open
  useEffect(() => {
    if (isStranded) leaveCommentMode()
  }, [isStranded, leaveCommentMode])
  const commentOn = (words: string): void => {
    onChange({ text: withQuote(t.openRequest.quoted(words), draft.text) })
    open.startComment()
  }
  const wholeTitle = useWholeTitle(request.title)
  // The request that was put off or taken back here: the button that did it is gone, and the one that comes for it has the focus.
  const [isFollowing, setFollowing] = useState(false)
  const follow = (): void => setFollowing(true)
  const over = (
    <>
      {item.held === undefined ? null : <HeldCard item={item} held={item.held} onNext={onNext} isFollowing={isFollowing} onTakeBack={follow} />}
      {wholeTitle.line}
    </>
  )
  const placed = hasPage ? placedPostsOf(item, me.account.id) : []
  const talk = { item, draft, open, links, drawerId, canComment }
  return { titleId, bodyId, menuId, composerId, isAtPlace, wholeTitle, over, placed, author, hasPage, commentOn, talk, later: { isFollowing, onPutOff: follow } }
}

/**
 * One open request. What the author wrote has the room: the request's page, which fills it, or the explanation as it is read. The head over it has the two things that can be done: to comment, in a
 * drawer or beside a section, and to decide, in a menu. Each section with comments has a pin that leads to them.
 */
function InboxDocument(props: InboxItemProps) {
  const { me, item, draft, signing, conditions, onConditionsChange, onChange, onSend, isHeld, onReadExplanation, whole, onBack, dock, onPutOff } = props
  const { t } = useI18n()
  const { request } = item
  const { titleId, bodyId, menuId, composerId, isAtPlace, wholeTitle, over, placed, author, hasPage, commentOn, talk, later } = useDocument(props)
  const { open, links, drawerId, canComment } = talk
  const { pageLinks, isDrawn, setDrawn, marked, setMarked } = open
  const prepareQuote: PrepareQuote | undefined = canComment && dock === undefined && !props.isCovered && !isAtPlace && !isDrawn && !open.isDeciding && !open.isCommentMode
    ? (place, words) => {
        const quotePrefix = withQuote(t.openRequest.quoted(words), '')
        const text = quotePrefix + draft.text
        if (charactersOver(sentTextOf({ place, text })) > 0) return undefined
        return () => {
          onChange({ place, text })
          open.startQuoteAt(place.id, quotePrefix)
        }
      }
    : undefined
  const composer = canComment && isAtPlace ? (
    <OnDemandPart source={placeComposer} shape={null}>
      {(Composer) => (
        <Composer id={composerId} item={item} draft={draft} signing={signing} isHeld={isHeld} onChange={onChange} onSend={onSend} onClose={open.closeCommentAt} box={pageLinks.boxes?.find((one) => one.id === open.commentPlace)} quotePrefix={open.quotePrefix} />
      )}
    </OnDemandPart>
  ) : null
  return (
    <article className="inbox-item is-request" aria-labelledby={titleId}>
      <div className="request-mid">
        <RequestHead me={me} item={item} titleId={titleId} titleRef={wholeTitle.heading} conditions={conditions} onConditionsChange={onConditionsChange} isHeld={isHeld} onReadExplanation={onReadExplanation} onBack={onBack}>
          {dock === undefined ? <Tools {...talk} signing={signing} isHeld={isHeld} onChange={onChange} onSend={onSend} whole={whole} menuId={menuId} later={later} /> : null}
        </RequestHead>
        <CannotSignLine item={item} draft={draft} signing={signing} isDeciding={open.isDeciding} isDrawn={open.isDrawn} />
        {open.isCommentMode && pageLinks.isPicking ? <p className="request-pointing" role="status">{t.openRequest.commentModeIsOn}</p> : null}
        {hasPage ? (
          <div className="page-pane">
            {over}
            <RequestedPage request={request} author={author} binding={pageLinks.binding} places={pageLinks.places} posts={placed} boxes={pageLinks.boxes} marked={marked} onMark={setMarked} onPin={open.openComment} composer={composer} prepareQuote={prepareQuote} />
          </div>
        ) : (
          <RequestText id={bodyId} request={request} author={author} title={over} onComment={canComment ? commentOn : undefined} />
        )}
        {dock?.({ talk: <Talk {...talk} isBesideNote />, later: <PutOff item={item} look="dock" onPutOff={onPutOff} />, recommendedByPage: links?.recommended })}
      </div>
      <Sidebar sidebar={open.sidebar} id={`${drawerId}-side`}>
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
              <CommentDrawer id={drawerId} item={item} viewerId={me.account.id} draft={draft} signing={signing} isHeld={isHeld} links={links} placed={placed} marked={marked} markedPlace={open.markedPlace} onMark={setMarked} onShow={open.showPlace} quotedBody={hasPage ? undefined : { id: bodyId, onShow: (words) => open.showWordsOf(bodyId, words) }} onChange={onChange} onSend={onSend} onClose={() => setDrawn(false)} focusAsked={open.focusAsked} isComposingAtPlace={composer !== null} />
            )}
          </OnDemandPart>
        ) : null}
      </Sidebar>
    </article>
  )
}
