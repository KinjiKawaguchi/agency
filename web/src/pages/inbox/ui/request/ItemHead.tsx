import type { Me } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import type { DeskItem } from '@/entities/request'
import type { Conditions } from '../../model/conditions'
import { ExplanationChanged } from './explanation/ExplanationChanged'
import { namedIn, placeOf, requestEntryOf } from '../../model/entries'
import { SHOW_KIND_ON_ITEM } from '../../model/kinds'
import { CardOf } from '../CardOf'
import { ViaLine, ViaMark } from '../ViaMark'

/** Where the name stands in the words, so that it can be drawn as a name with a card. It is no part of any name. */
const NAME = '{name}'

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
  const [before, after] = text.detail.from(NAME, fmt.relative(item.request.createdAt, t.time.justNow)).split(NAME)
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
        {fmt.isTime(item.request.createdAt) ? (
          <span>
            {before}
            <CardOf isPressed who={namedIn(item.view, item.drafter)}>
              {entry.raisedBy}
            </CardOf>
            {after}
          </span>
        ) : (
          <span>{t.time.unknown}</span>
        )}
        {item.relayedFor === undefined ? null : <span className="pile-for">{t.desk.pile.answerFor(item.relayedFor)}</span>}
        {entry.waiting > 0 ? <span>{text.detail.blocked(entry.waiting)}</span> : null}
      </p>
      {isHeld ? <ExplanationChanged onRead={onReadExplanation} /> : null}
    </>
  )
}
