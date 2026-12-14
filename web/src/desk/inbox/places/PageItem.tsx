import '../../../i18n/areas/pagePlaces'
import { Suspense, lazy, useCallback, useEffect, useState } from 'react'
import { useI18n } from '../../../i18n'
import { printable } from '../../../shared/printable'
import { canDecide } from '../../items'
import { DecideBox } from '../DecideBox'
import { deciderOf } from '../entries'
import { Feed } from '../Feed'
import type { InboxItemProps } from '../InboxItem'
import { ItemHead } from '../ItemHead'
import { listKindOf } from '../kinds'
import { placedPostsOf, PlacesComments } from './PlacesComments'
import type { Place } from './places'
import { PlacePicker } from './PlacePicker'
import { usePageLinks } from './usePageLinks'
import './places.css'

/** The page and what joins it to its header are loaded when a request with a page is opened. */
const PageMain = lazy(() => import('./PageMain'))

type Panel = 'thread' | 'comments' | 'decide'

/**
 * An open request with a page (the owner's layout of 12/11): the page takes the main area, and the request's header holds the thread, the comments on the page's places and the box to decide, each
 * opened by its button in the header, one at a time. What the page recommends is told in the box, as the page's; only the box's own Decide, signed on this device, decides.
 */
export default function PageItem({ me, item, draft, signing, conditions, onConditionsChange, onChange, onSend, isHeld, onReadExplanation, onBack }: InboxItemProps) {
  const { t } = useI18n()
  const text = t.desk.inbox
  const words = t.pagePlaces
  const titleId = `item-title-${item.key}`
  const panelId = `item-panel-${item.key}`
  const [open, setOpen] = useState<Panel | null>(null)
  // A place pressed in the page is what the words are about: the box opens with it.
  const onPicked = useCallback(
    (place: Place) => {
      onChange({ place })
      setOpen('decide')
    },
    [onChange],
  )
  const links = usePageLinks(onPicked)
  const { isPicking, stopPicking } = links
  // A pick ends when the box it was asked from closes.
  useEffect(() => {
    if (open !== 'decide' && isPicking) stopPicking()
  }, [open, isPicking, stopPicking])
  const toggle = (panel: Panel): void => setOpen((now) => (now === panel ? null : panel))
  const author = item.drafter?.label ?? printable(item.request.from)
  const threadCount = item.request.thread?.length ?? 0 /* stand-in-ok(optional): the node leaves the thread out when a request has none */
  const placedCount = placedPostsOf(item, me.account.id, text.thread.you).length
  const decider = deciderOf(item)
  const isQuestion = listKindOf(item.request.kind) === 'question'
  // What the page recommends, as the box tells it: only for a key of the request's options.
  const recommendedOf = (key: string | undefined) => {
    const option = item.request.options.find((one) => one.key === key)
    return option === undefined ? undefined : { key: option.key, note: words.recommends(author, option.text), mark: words.recommendsMark }
  }
  return (
    <article className="inbox-item is-page" aria-labelledby={titleId}>
      {onBack === undefined ? null : (
        <button type="button" className="inbox-back" onClick={onBack}>
          <span aria-hidden="true">‹ </span>
          {text.detail.back}
        </button>
      )}
      <header className="inbox-item-head inbox-page-head">
        <ItemHead me={me} item={item} titleId={titleId} conditions={conditions} onConditionsChange={onConditionsChange} isHeld={isHeld} onReadExplanation={onReadExplanation} />
        <div className="inbox-page-tools" role="group" aria-label={words.tools}>
          <button type="button" className="btn" aria-expanded={open === 'thread'} aria-controls={panelId} onClick={() => toggle('thread')}>
            {words.thread(threadCount)}
          </button>
          <button type="button" className="btn" aria-expanded={open === 'comments'} aria-controls={panelId} onClick={() => toggle('comments')}>
            {words.comments(placedCount)}
          </button>
          {canDecide(item) ? (
            <button type="button" className="btn primary" aria-expanded={open === 'decide'} aria-controls={panelId} onClick={() => toggle('decide')}>
              {isQuestion ? text.box.reply : text.box.decide}
            </button>
          ) : (
            <p className="inbox-others">{decider === undefined ? text.card.othersLineUnnamed : text.card.othersLine(decider)}</p>
          )}
        </div>
        {open === null ? null : (
          <section id={panelId} className="inbox-page-panel" aria-label={open === 'thread' ? words.thread(threadCount) : open === 'comments' ? words.comments(placedCount) : text.box.decide}>
            <button type="button" className="btn quiet inbox-page-close" onClick={() => setOpen(null)}>
              {words.close}
            </button>
            {open === 'thread' ? <Feed item={item} viewerId={me.account.id} places={links.places} isPageApart /> : null}
            {open === 'comments' ? <PlacesComments item={item} viewerId={me.account.id} places={links.places} onShow={links.canPickInPage ? links.show : undefined} /> : null}
            {open === 'decide' && canDecide(item) ? (
              <DecideBox
                item={item}
                draft={draft}
                signing={signing}
                isHeld={isHeld}
                onChange={onChange}
                onSend={onSend}
                recommended={recommendedOf(links.recommended)}
                beforeNote={<PlacePicker links={links} place={draft.place} onChange={(place) => onChange({ place })} id={`${panelId}-place`} />}
              />
            ) : null}
          </section>
        )}
      </header>
      <div className="inbox-page-main">
        <Suspense fallback={<p className="muted">{t.desk.inbox.explanation.pageDrawing}</p>}>
          <PageMain request={item.request} author={author} binding={links.binding} />
        </Suspense>
      </div>
    </article>
  )
}
