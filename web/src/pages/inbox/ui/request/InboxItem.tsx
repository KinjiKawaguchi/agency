import { Suspense, lazy, useCallback, useEffect, useRef, useState } from 'react'
import type { Me } from '@/api/clientApi'
import type { SigningState } from '@/device/useDecide'
import { useI18n } from '@/i18n'
import { useMediaQuery } from '@/shared/useMediaQuery'
import type { Draft } from '@/entities/draft'
import { canDecide, type DeskItem } from '@/entities/request'
import type { Conditions } from '../../model/conditions'
import { DecideBar } from '../decide/DecideBar'
import { DecideBox } from '../decide/DecideBox'
import { DecideSheet } from '@/shared/sheet'
import { askAgain } from '@/shared/lib/loading'
import { deciderOf } from '../../model/entries'
import { hasPageIn } from './explanation/hasPage'
import { useRichRequests } from './explanation/useRichRequests'
import { Feed } from './Feed'
import { ItemHead } from './ItemHead'
import { InboxItemSkeleton } from '../InboxSkeleton'
import { useInView } from './useInView'
import './item.css'

export interface InboxItemProps {
  me: Me
  item: DeskItem
  draft: Draft
  signing: SigningState
  /** What narrows the inbox: the team's tag above the title narrows it to this team, and takes that off again. */
  conditions: Conditions
  onConditionsChange: (next: Conditions) => void
  onChange: (change: Partial<Draft>) => void
  onSend: (asComment: boolean) => void
  /** The explanation is not the one the owner was shown (the runtime replaced it): the note says so, and what sends waits until the owner has read it. */
  isHeld: boolean
  onReadExplanation: () => void
  /** Goes back to the list, where the list and the open request are not side by side (a phone). */
  onBack?: (() => void) | undefined
}

/** From this width the list and the open request are side by side, and the open request scrolls by itself. */
const WIDE = '(min-width: 720px)'

/** The layout of a request with a page is loaded when one is opened: the script every page loads does not carry it. */
const PageItem = lazy(() => askAgain(() => import('./places/PageItem')))

/** One open request. A request with a page that is drawn has the page in its main area and the rest in its header (`PageItem`); any other is read as posts. */
export function InboxItem(props: InboxItemProps) {
  const { explanation } = props.item.request
  // Stryker disable next-line ConditionalExpression,EqualityOperator: the desk page asks the same question of the same cache for the open request before this is drawn, so the answer is there whether or not this asks
  const isRich = useRichRequests(explanation !== undefined)
  if (!isRich || !hasPageIn(explanation)) return <PostsItem {...props} />
  return (
    <Suspense fallback={<InboxItemSkeleton />}>
      <PageItem {...props} />
    </Suspense>
  )
}

/** An open request read as posts: its title, the box to decide, and then the posts, the newest first and the first explanation last. */
function PostsItem({ me, item, draft, signing, conditions, onConditionsChange, onChange, onSend, isHeld, onReadExplanation, onBack }: InboxItemProps) {
  const { t } = useI18n()
  const text = t.desk.inbox
  const titleId = `item-title-${item.key}`
  const decider = deciderOf(item)
  const isWide = useMediaQuery(WIDE)
  const article = useRef<HTMLElement>(null)
  const box = useRef<HTMLDivElement>(null)
  const isBoxInView = useInView(box, isWide ? article : undefined)
  const [isSheetOpen, setIsSheetOpen] = useState(false)
  // Stryker disable next-line ArrayDeclaration: a state setter is the same for the component's life, so a callback that depends on it is made once either way
  const closeSheet = useCallback(() => setIsSheetOpen(false), [])
  // An explanation replaced under an open box: the box closes, and the note is what is left to read.
  useEffect(() => {
    // Stryker disable next-line ConditionalExpression: the buttons that open the box are disabled while an explanation is held, so the box is never open when it stops being held; closing it then would change nothing
    if (isHeld) setIsSheetOpen(false)
  }, [isHeld])
  return (
    <article className="inbox-item" aria-labelledby={titleId} ref={article}>
      {onBack === undefined ? null : (
        <button type="button" className="inbox-back" onClick={onBack}>
          <span aria-hidden="true">‹ </span>
          {text.detail.back}
        </button>
      )}
      <header className="inbox-item-head">
        <ItemHead me={me} item={item} titleId={titleId} conditions={conditions} onConditionsChange={onConditionsChange} isHeld={isHeld} onReadExplanation={onReadExplanation} />
      </header>
      {canDecide(item) ? (
        <div className="inbox-act" ref={box}>
          <DecideBox item={item} draft={draft} signing={signing} isHeld={isHeld} onChange={onChange} onSend={onSend} />
        </div>
      ) : (
        <p className="inbox-others">{decider === undefined ? text.card.othersLineUnnamed : text.card.othersLine(decider)}</p>
      )}
      <div className="inbox-feed">
        <Feed item={item} viewerId={me.account.id} />
      </div>
      {canDecide(item) && !isBoxInView ? <DecideBar item={item} draft={draft} isHeld={isHeld} onSend={onSend} onOpen={() => setIsSheetOpen(true)} /> : null}
      {isSheetOpen && canDecide(item) ? (
        <DecideSheet onClose={closeSheet}>
          <DecideBox
            item={item}
            draft={draft}
            signing={signing}
            idPrefix="sheet-"
            isHeld={isHeld}
            onChange={onChange}
            onSend={(asComment) => {
              closeSheet()
              onSend(asComment)
            }}
          />
        </DecideSheet>
      ) : null}
    </article>
  )
}
