import '@/i18n/areas/pagePlaces'
import { Suspense, lazy, useCallback, useEffect, useState } from 'react'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { printable } from '@/shared/printable'
import { Sidebar } from '@/shared/sidebar'
import { canDecide } from '@/entities/request'
import { DecideBox } from '../../decide/DecideBox'
import { DecideMenu } from '../../decide/DecideMenu'
import '../requestHead.css'
import { deciderOf, requestEntryOf } from '../../../model/entries'
import { Feed } from '../Feed'
import type { InboxItemProps } from '../InboxItem'
import { CommentComposer } from '../../decide/CommentComposer'
import { PageDrawer } from './PageDrawer'
import { PageHead } from './PageHead'
import { placedPostsOf, PlacesComments } from './PlacesComments'
import type { Place } from '@/entities/explanation'
import { askAgain } from '@/shared/lib/loading'
import { PlacePicker } from './PlacePicker'
import { useDrawer } from './useDrawer'
import { usePageLinks } from './usePageLinks'
import { isRepliedTo } from '../../../model/kinds'
import './places.css'

/** The page and what joins it to its header are loaded when a request with a page is opened. */
const PageMain = lazy(() => askAgain(() => import('./PageMain')))

/**
 * An open request with a page (the owner's mock v3 of 12/15): the page fills the main pane under one header bar, which has the title, who raised it and when, and two buttons: the drawer of the thread
 * and the comments on the page's places, and Decide, whose menu holds the box to decide. Each comment is a numbered pin on its place in the page, and the pin and the comment lead to each other. What
 * the page recommends is told in the box, as the page's; only the box's own Decide, signed on this device, decides.
 */
export default function PageItem({ me, item, draft, signing, onChange, onSend, isHeld, onReadExplanation, onBack }: InboxItemProps) {
  const { t } = useI18n()
  const words = t.pagePlaces
  const titleId = `item-title-${item.key}`
  const drawerId = `item-drawer-${item.key}`
  const drawer = useDrawer()
  const setDrawer = drawer.set
  const [isDeciding, setIsDeciding] = useState(false)
  const [marked, setMarked] = useState<string | undefined>(undefined)
  const [hasPicked, setHasPicked] = useState(false)
  // A place pressed in the page is what the next comment is about: the drawer opens on the comments with the box to write it, unless the menu to decide asked for it.
  const onPicked = useCallback(
    (place: Place) => {
      onChange({ place })
      setHasPicked(true)
      if (!isDeciding) setDrawer('comments')
    },
    [onChange, isDeciding, setDrawer],
  )
  const links = usePageLinks(onPicked)
  const { isPicking, stopPicking } = links
  // A pick ends when what asked for it closes.
  useEffect(() => {
    if (drawer.tab === null && !isDeciding && isPicking) stopPicking()
  }, [drawer.tab, isDeciding, isPicking, stopPicking])
  const author = item.drafter?.label ?? printable(item.request.from)
  const raisedBy = requestEntryOf(me, item).raisedBy
  const threadCount = item.request.thread?.length ?? 0 /* stand-in-ok(optional): the node leaves the thread out when a request has none */
  const posts = placedPostsOf(item, me.account.id, t.desk.inbox.thread.you)
  const decider = deciderOf(item)
  const isQuestion = isRepliedTo(item.request.kind)
  // What the page recommends, as the box tells it: only for a key of the request's options.
  const recommendedOf = (key: string | undefined) => {
    const option = item.request.options.find((one) => one.key === key)
    return option === undefined ? undefined : { key: option.key, mark: words.recommendsMark }
  }
  const toggleDrawer = (): void => setDrawer(drawer.tab === null ? drawer.lastTab : null)
  // On a phone the drawer and the menu both cover the page: one is open at a time.
  const { isPhone } = drawer
  const decideMenu = useCallback(
    (open: boolean) => {
      setIsDeciding(open)
      if (open && isPhone) setDrawer(null)
    },
    [isPhone, setDrawer],
  )
  // A pin pressed in the page opens its comment in the drawer.
  const openComment = useCallback(
    (key: string) => {
      setDrawer('comments')
      setMarked(key)
    },
    [setDrawer],
  )
  useEffect(() => {
    if (drawer.tab !== 'comments' || marked === undefined) return
    const number = posts.find((post) => post.key === marked)?.number
    // jsdom draws nothing and has no scrolling: there the comment is only marked.
    document.getElementById(`page-comment-${number}`)?.scrollIntoView?.({ block: 'nearest' })
  }, [drawer.tab, marked, posts])
  return (
    <article className="inbox-item is-page" aria-labelledby={titleId} data-drawer={drawer.tab ?? undefined}>
      <div className="page-mid">
        <PageHead item={item} titleId={titleId} author={raisedBy} isHeld={isHeld} onReadExplanation={onReadExplanation} onBack={onBack}>
          <IconButton icon="chat" className="request-icon" label={words.openDrawer(threadCount, posts.length)} aria-pressed={drawer.tab !== null} aria-controls={drawerId} onClick={toggleDrawer} />
          <DecideMenu id={`item-decide-${item.key}`} isQuestion={isQuestion} isOpen={isDeciding} onOpenChange={decideMenu} isEscapeTaken={isPicking}>
            {canDecide(item) ? (
              <DecideBox
                item={item}
                draft={draft}
                signing={signing}
                isHeld={isHeld}
                onChange={onChange}
                onSend={(asComment) => {
                  setIsDeciding(false)
                  onSend(asComment)
                }}
                recommended={recommendedOf(links.recommended)}
                isCommentInThread
                beforeNote={<PlacePicker links={links} place={draft.place} onChange={(place) => onChange({ place })} id={`item-decide-${item.key}-place`} />}
              />
            ) : (
              <p className="inbox-others">{decider === undefined ? t.desk.inbox.card.othersLineUnnamed : t.desk.inbox.card.othersLine(decider)}</p>
            )}
          </DecideMenu>
        </PageHead>
        <div className="page-pane">
          <Suspense fallback={<p className="muted page-drawing">{t.desk.inbox.explanation.pageDrawing}</p>}>
            <PageMain request={item.request} author={author} binding={links.binding} posts={posts} boxes={links.boxes} marked={marked} onMark={setMarked} onPin={openComment} />
          </Suspense>
        </div>
      </div>
      <Sidebar sidebar={drawer.sidebar} id={`${drawerId}-side`} folded={null} hasOwnHide>
        {drawer.tab === null ? null : (
          <PageDrawer
            id={drawerId}
            tab={drawer.tab}
            onTab={setDrawer}
            onClose={() => setDrawer(null)}
            threadCount={threadCount}
            commentCount={posts.length}
            composer={canDecide(item) ? <CommentComposer item={item} draft={draft} signing={signing} isHeld={isHeld} onChange={onChange} onSend={onSend} id={`${drawerId}-words`} isFocused={hasPicked} /> : null}
          >
            {drawer.tab === 'thread' ? (
              <Feed item={item} viewerId={me.account.id} places={links.places} isPageApart />
            ) : (
              <>
                {canDecide(item) ? <PlacePicker links={links} place={draft.place} onChange={(place) => onChange({ place })} id={`${drawerId}-place`} /> : null}
                <PlacesComments posts={posts} places={links.places} onShow={links.canPickInPage ? links.show : undefined} marked={marked} onMark={setMarked} />
              </>
            )}
          </PageDrawer>
        )}
      </Sidebar>
    </article>
  )
}
