import '@/i18n/areas/putOff'
import '@/i18n/areas/inboxPage'
import '@/i18n/areas/openRequest'
import type { ReactNode } from 'react'
import type { Me } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { Info } from '@/shared/ui/info'
import { PlainButton } from '@/shared/ui/plain-button'
import { WhoFace } from '@/entities/participant'
import { canDecide, type DeskItem } from '@/entities/request'
import type { Conditions } from '../../model/conditions'
import { deciderOf, namedIn, placeOf, requestEntryOf } from '../../model/entries'
import { CardOf } from '../CardOf'
import { ExplanationChanged } from './explanation/ExplanationChanged'
import { ViaLine, ViaMark } from '../ViaMark'
import './requestHead.css'

interface RequestHeadProps {
  me: Me
  item: DeskItem
  titleId: string
  /** Takes the title, to tell whether it is drawn whole. */
  titleRef: (heading: HTMLElement | null) => void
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

/** The one bar over the open request: its title, who raised it, its team and when; the buttons at the right. What has to be known before it is decided, and what holds the owner back, is said under it. */
export function RequestHead({ me, item, titleId, titleRef, conditions, onConditionsChange, isHeld, onReadExplanation, onBack, children }: RequestHeadProps) {
  const { t } = useI18n()
  const text = t.inboxPage
  return (
    <header className="request-head">
      <div className="request-head-row">
        {onBack === undefined ? null : <IconButton icon="back" className="request-icon is-quiet" label={text.detail.back} onClick={onBack} />}
        <div className="request-head-text">
          <h2 id={titleId} ref={titleRef}>
            {item.request.title}
          </h2>
          <RequestMeta me={me} item={item} conditions={conditions} onConditionsChange={onConditionsChange} />
        </div>
        <div className="request-head-act" role="group" aria-label={t.openRequest.tools}>
          {children}
        </div>
      </div>
      <div className="request-lines">
        <ViaLine request={item.request} />
        <WhoAnswers item={item} />
        {isHeld ? <ExplanationChanged onRead={onReadExplanation} /> : null}
      </div>
    </header>
  )
}

/** Whom the viewer answers for, and whose answer a request waits for that is not the viewer's to decide. */
function WhoAnswers({ item }: Pick<RequestHeadProps, 'item'>) {
  const { t } = useI18n()
  const text = t.openRequest
  const decider = deciderOf(item)
  return (
    <>
      {item.relayedFor === undefined ? null : (
        <p className="request-line">
          <Icon name="stand-in" />
          {text.insteadOf(item.relayedFor)}
          <Info label={text.aboutInsteadOf}>{text.whyInsteadOf(item.relayedFor)}</Info>
        </p>
      )}
      {canDecide(item) ? null : (
        <p className="request-line is-others">
          <Icon name="clock" />
          {item.inTalk ? t.putOff.waiting : decider === undefined ? text.waitsForOther : text.waitsFor(decider)}
        </p>
      )}
    </>
  )
}

/** The line under the title. */
function RequestMeta({ me, item, conditions, onConditionsChange }: Pick<RequestHeadProps, 'me' | 'item' | 'conditions' | 'onConditionsChange'>) {
  const { t, fmt } = useI18n()
  const text = t.inboxPage
  const entry = requestEntryOf(me, item)
  const place = `${entry.org}/${entry.team}`
  const isOnlyHere = conditions.places.includes(place)
  return (
    <div className="request-meta">
      <WhoFace who={{ name: entry.raisedBy, kind: item.drafter?.kind }} size="xs" />
      <CardOf isPressed who={namedIn(item.view, item.drafter)}>
        <b className="request-from">{entry.raisedBy}</b>
      </CardOf>
      <PlainButton look="bare" className="request-team" aria-pressed={isOnlyHere} title={text.detail.onlyThisTeam} onClick={() => onConditionsChange({ ...conditions, places: isOnlyHere ? conditions.places.filter((one) => one !== place) : [...conditions.places.filter((one) => one !== entry.org), place] })}>
        {placeOf(entry, me.orgs.length > 1)}
      </PlainButton>
      <span className="request-when">{fmt.isTime(item.request.createdAt) ? fmt.relative(item.request.createdAt, t.time.justNow) : t.time.unknown}</span>
      <ViaMark request={item.request} />
    </div>
  )
}
