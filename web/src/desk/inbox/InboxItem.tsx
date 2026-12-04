import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { Me } from '../../api/clientApi'
import type { SigningState } from '../../device/useDecide'
import { useI18n } from '../../i18n'
import { useMediaQuery } from '../../shared/useMediaQuery'
import type { Draft } from '../drafts'
import { canDecide, type DeskItem } from '../items'
import type { Conditions } from './conditions'
import { DecideBar } from './DecideBar'
import { DecideBox } from './DecideBox'
import { DecideSheet } from './DecideSheet'
import { ExplanationChanged } from './explanation/ExplanationChanged'
import { deciderOf, placeOf, requestEntryOf } from './entries'
import { Feed } from './Feed'
import { SHOW_KIND_ON_ITEM } from './kinds'
import { useInView } from './useInView'
import { ViaLine, ViaMark } from './ViaMark'
import './item.css'

interface InboxItemProps {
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

/** One open request: its title, the box to decide, and then the posts, the newest first and the first explanation last. */
export function InboxItem({ me, item, draft, signing, conditions, onConditionsChange, onChange, onSend, isHeld, onReadExplanation, onBack }: InboxItemProps) {
  const { t, fmt } = useI18n()
  const text = t.desk.inbox
  const entry = useMemo(() => requestEntryOf(me, item), [me, item])
  const place = `${entry.org}/${entry.team}`
  const isOnlyHere = conditions.places.includes(place)
  const titleId = `item-title-${item.key}`
  const decider = deciderOf(item)
  const isWide = useMediaQuery(WIDE)
  const article = useRef<HTMLElement>(null)
  const box = useRef<HTMLDivElement>(null)
  const isBoxInView = useInView(box, isWide ? article : undefined)
  const [isSheetOpen, setIsSheetOpen] = useState(false)
  const closeSheet = useCallback(() => setIsSheetOpen(false), [])
  // An explanation replaced under an open box: the box closes, and the note is what is left to read.
  useEffect(() => {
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
        <div className="inbox-item-tags">
          {SHOW_KIND_ON_ITEM ? <span className="inbox-kind">{text.kinds[entry.kind]}</span> : null}
          <button type="button" className="inbox-tag as-button" aria-pressed={isOnlyHere} title={text.detail.onlyThisTeam} onClick={() => onConditionsChange({ ...conditions, places: isOnlyHere ? conditions.places.filter((one) => one !== place) : [...conditions.places.filter((one) => one !== entry.org), place] })}>
            {placeOf(entry, me.orgs.length > 1)}
          </button>
          <ViaMark request={item.request} />
        </div>
        <ViaLine request={item.request} />
        <h2 id={titleId}>{item.request.title}</h2>
        <p className="inbox-item-meta">
          {/* A time that cannot be read is said as the word alone: "From X · Time not known" would put the word where a time stands. */}
          <span>{fmt.isTime(item.request.createdAt) ? text.detail.from(entry.raisedBy, fmt.relative(item.request.createdAt, t.time.justNow)) : t.time.unknown}</span>
          {item.relayedFor === undefined ? null : <span className="pile-for">{t.desk.pile.answerFor(item.relayedFor)}</span>}
          {entry.waiting > 0 ? <span>{text.detail.blocked(entry.waiting)}</span> : null}
        </p>
        {isHeld ? <ExplanationChanged onRead={onReadExplanation} /> : null}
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
