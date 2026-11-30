import { useMemo } from 'react'
import type { Me } from '../../api/clientApi'
import type { SigningState } from '../../device/useDecide'
import { useI18n } from '../../i18n'
import type { Draft } from '../drafts'
import { canDecide, type DeskItem } from '../items'
import type { Conditions } from './conditions'
import { DecideBox } from './DecideBox'
import { deciderOf, placeOf, requestEntryOf } from './entries'
import { Feed } from './Feed'
import { SHOW_KIND_ON_ITEM } from './kinds'
import './item.css'

interface InboxItemProps {
  me: Me
  item: DeskItem
  draft: Draft
  isSending: boolean
  signing: SigningState
  /** What narrows the inbox: the team's tag above the title narrows it to this team, and takes that off again. */
  conditions: Conditions
  onConditionsChange: (next: Conditions) => void
  onChange: (change: Partial<Draft>) => void
  onSend: (asComment: boolean) => void
}

/** One open request: its title, the box to decide, and then the posts, the newest first and the first explanation last. */
export function InboxItem({ me, item, draft, isSending, signing, conditions, onConditionsChange, onChange, onSend }: InboxItemProps) {
  const { t, fmt } = useI18n()
  const text = t.desk.inbox
  const entry = useMemo(() => requestEntryOf(me, item), [me, item])
  const place = `${entry.org}/${entry.team}`
  const isOnlyHere = conditions.places.includes(place)
  const titleId = `item-title-${item.key}`
  const decider = deciderOf(item)
  return (
    <article className="inbox-item" aria-labelledby={titleId}>
      <header className="inbox-item-head">
        <div className="inbox-item-tags">
          {SHOW_KIND_ON_ITEM ? <span className="inbox-kind">{text.kinds[entry.kind]}</span> : null}
          <button type="button" className="inbox-tag as-button" aria-pressed={isOnlyHere} title={text.detail.onlyThisTeam} onClick={() => onConditionsChange({ ...conditions, places: isOnlyHere ? conditions.places.filter((one) => one !== place) : [...conditions.places.filter((one) => one !== entry.org), place] })}>
            {placeOf(entry, me.orgs.length > 1)}
          </button>
        </div>
        <h2 id={titleId}>{item.request.title}</h2>
        <p className="inbox-item-meta">
          <span>{text.detail.from(entry.raisedBy, fmt.relative(item.request.createdAt, t.time.justNow))}</span>
          {item.relayedFor === undefined ? null : <span className="pile-for">{t.desk.pile.answerFor(item.relayedFor)}</span>}
          {entry.waiting > 0 ? <span>{text.detail.blocked(entry.waiting)}</span> : null}
        </p>
      </header>
      {canDecide(item) ? (
        <DecideBox item={item} draft={draft} isSending={isSending} signing={signing} onChange={onChange} onSend={onSend} />
      ) : (
        <p className="inbox-others">{decider === undefined ? text.card.othersLineUnnamed : text.card.othersLine(decider)}</p>
      )}
      <Feed item={item} viewerId={me.account.id} />
    </article>
  )
}
