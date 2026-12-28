import type { Me } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import type { DeskItem } from '@/entities/request'
import type { Conditions } from '../../model/conditions'
import { ExplanationChanged } from './explanation/ExplanationChanged'
import { placeOf, requestEntryOf } from '../../model/entries'
import { SHOW_KIND_ON_ITEM } from '../../model/kinds'
import { ViaLine, ViaMark } from '../ViaMark'

interface ItemHeadProps {
  me: Me
  item: DeskItem
  titleId: string
  conditions: Conditions
  onConditionsChange: (next: Conditions) => void
  isHeld: boolean
  onReadExplanation: () => void
}

/** What heads an open request: the team's tag (which narrows the inbox to the team), the mark of an agent key, the title, who raised it and when, and the note of a replaced explanation. */
export function ItemHead({ me, item, titleId, conditions, onConditionsChange, isHeld, onReadExplanation }: ItemHeadProps) {
  const { t, fmt } = useI18n()
  const text = t.desk.inbox
  const entry = requestEntryOf(me, item)
  const place = `${entry.org}/${entry.team}`
  const isOnlyHere = conditions.places.includes(place)
  return (
    <>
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
    </>
  )
}
