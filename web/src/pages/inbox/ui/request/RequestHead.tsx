import '@/i18n/areas/inboxPage'
import '@/i18n/areas/openRequest'
import type { ReactNode } from 'react'
import type { Me } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { PlainButton } from '@/shared/ui/plain-button'
import { WhoFace } from '@/entities/participant'
import { canDecide, type DeskItem } from '@/entities/request'
import type { Conditions } from '../../model/conditions'
import { deciderOf, namedIn, placeOf, requestEntryOf } from '../../model/entries'
import { CardOf } from '../CardOf'
import { ExplanationChanged } from './explanation/ExplanationChanged'
import { ViaLine, ViaMark } from '../ViaMark'
import './requestHead.css'

/** Where the name stands in the words, so that it can be drawn as a name with a card. It is no part of any name. */
const NAME = '{name}'

interface RequestHeadProps {
  me: Me
  item: DeskItem
  titleId: string
  /** What narrows the inbox: the team's tag narrows it to this team, and takes that off again. */
  conditions: Conditions
  onConditionsChange: (next: Conditions) => void
  isHeld: boolean
  onReadExplanation: () => void
  /** Goes back to the list, on a phone. */
  onBack: (() => void) | undefined
  /** What can be done with the request: the buttons at the right. */
  children: ReactNode
}

/** The one bar over the open request: its title, who raised it and when, its team, and what has to be known before it is decided; the buttons at the right. What holds the owner back is said under it. */
export function RequestHead({ me, item, titleId, conditions, onConditionsChange, isHeld, onReadExplanation, onBack, children }: RequestHeadProps) {
  const { t } = useI18n()
  const text = t.inboxPage
  const decider = deciderOf(item)
  return (
    <header className="request-head">
      <div className="request-head-row">
        {onBack === undefined ? null : <IconButton icon="back" className="request-icon is-quiet" label={text.detail.back} onClick={onBack} />}
        <div className="request-head-text">
          <h2 id={titleId}>{item.request.title}</h2>
          <RequestMeta me={me} item={item} conditions={conditions} onConditionsChange={onConditionsChange} />
          <ViaLine request={item.request} />
        </div>
        <div className="request-head-act" role="group" aria-label={t.openRequest.tools}>
          {children}
        </div>
      </div>
      {canDecide(item) ? null : (
        <p className="inbox-others">
          <Icon name="clock" />
          {decider === undefined ? text.card.othersLineUnnamed : text.card.othersLine(decider)}
        </p>
      )}
      {isHeld ? <ExplanationChanged onRead={onReadExplanation} /> : null}
    </header>
  )
}

/** The line under the title. */
function RequestMeta({ me, item, conditions, onConditionsChange }: Pick<RequestHeadProps, 'me' | 'item' | 'conditions' | 'onConditionsChange'>) {
  const { t, fmt } = useI18n()
  const text = t.inboxPage
  const entry = requestEntryOf(me, item)
  const place = `${entry.org}/${entry.team}`
  const isOnlyHere = conditions.places.includes(place)
  const [before, after] = text.detail.from(NAME, fmt.relative(item.request.createdAt, t.time.justNow)).split(NAME)
  return (
    <div className="request-meta">
      <div className="request-who">
        <WhoFace who={{ name: entry.raisedBy, kind: item.drafter?.kind }} size="xs" />
        {/* A time that cannot be read is said as the word alone: "From X · Time not known" would put the word where a time stands. */}
        {fmt.isTime(item.request.createdAt) ? (
          <span className="request-from">
            {before}
            <CardOf isPressed who={namedIn(item.view, item.drafter)}>
              {entry.raisedBy}
            </CardOf>
            {after}
          </span>
        ) : (
          <span className="request-from">{t.time.unknown}</span>
        )}
      </div>
      <PlainButton look="bare" className="inbox-tag as-button" aria-pressed={isOnlyHere} title={text.detail.onlyThisTeam} onClick={() => onConditionsChange({ ...conditions, places: isOnlyHere ? conditions.places.filter((one) => one !== place) : [...conditions.places.filter((one) => one !== entry.org), place] })}>
        {placeOf(entry, me.orgs.length > 1)}
      </PlainButton>
      <ViaMark request={item.request} />
      {item.relayedFor === undefined ? null : (
        <span className="pile-for">
          <Icon name="stand-in" />
          {t.desk.pile.answerFor(item.relayedFor)}
        </span>
      )}
      {entry.waiting > 0 ? <span>{text.detail.blocked(entry.waiting)}</span> : null}
    </div>
  )
}
