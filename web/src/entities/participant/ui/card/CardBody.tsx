import { Link, useParams } from '@tanstack/react-router'
import type { ShownAgent } from '@/api/conversationAnswers'
import { orgAgentEntry, participantEntry, useTalkableAgents, useTalkLink } from '@/entities/conversation/@x/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { LoadNotice } from '@/shared/lib/loading'
import { Loading } from '@/shared/Skeleton'
import { PlainButton, plainLook } from '@/shared/ui/plain-button'
import type { Named } from '../../model/named'
import { useCard } from '../../model/useCard'
import { Asks } from '../Asks'
import { WhoFace } from '../Participant'
import { Place } from './Place'
import { Plan } from './Plan'
import { Tasks } from './Tasks'
import '@/shared/ui/theme.css'
import './card.css'
import '@/i18n/areas/whoCard'

/** A way out of the card is a link that is drawn as a button. */
const WAY = plainLook('outline', '[&_svg]:size-4')

/** Three lines of the card, while something of it is on its way. */
const CardWaits = () => (
  <Loading>
    <span className="who-card-waits" aria-hidden="true">
      <i className="skeleton" />
      <i className="skeleton" />
      <i className="skeleton" />
    </span>
  </Loading>
)

/** The way to the conversation with an agent the node lists; none where it is the one that is open. */
function Chat({ agent, onLeave }: { agent: ShownAgent; onLeave: () => void }) {
  const { t } = useI18n()
  const { onClick, ...link } = useTalkLink(agent)
  const here = useParams({ strict: false })
  if (here.org === agent.org && here.team === agent.team && here.talkWith === agent.talkWith) return null
  return (
    <Link
      {...link}
      className={WAY}
      onClick={(event) => {
        onClick(event)
        onLeave()
      }}
    >
      <Icon name="chat" />
      {t.whoCard.talk}
    </Link>
  )
}

/** The card of an agent or a person: the same wherever their name stands. Each part is there once it is known, and not at all where the node does not give it. */
export function CardBody({ who, onLeave }: { who: Named; onLeave: () => void }) {
  const { t } = useI18n()
  const { kind, state, member, place, awaited, plan, tasks, unread, isLoading, retry } = useCard(who)
  // What stands above them is still to come: the tasks wait for it, so that none moves under the pointer.
  const isPlanAwaited = plan?.status === 'loading'
  const agents = useTalkableAgents()
  const addressed = who.team === undefined || who.talkWith === undefined ? undefined : participantEntry(agents, who.org, who.team, who.talkWith)
  const agent = kind !== 'agent' ? undefined : (addressed ?? (member === undefined ? undefined : orgAgentEntry(agents, who.org, member)))
  return (
    <div className="who-card">
      <header>
        <WhoFace who={{ name: who.name, kind }} size="md" state={state} />
        <span>
          <b>{who.name}</b>
          {state === undefined ? null : <em data-state={state}>{t.icons.states[state]}</em>}
        </span>
      </header>
      {place !== undefined ? <Place {...place} /> : isLoading || who.teamLabel === undefined ? null : <p>{who.teamLabel}</p>}
      <Asks awaited={awaited} onLeave={onLeave} />
      {plan === undefined ? null : <Plan reading={plan} onLeave={onLeave} />}
      {tasks === undefined || isPlanAwaited ? null : <Tasks tasks={tasks} unread={unread} />}
      {isLoading ? <CardWaits /> : null}
      {retry === undefined ? null : (
        <LoadNotice line={t.whoCard.failed}>
          <PlainButton look="outline" onClick={retry}>
            {t.whoCard.again}
          </PlainButton>
        </LoadNotice>
      )}
      {agent === undefined && place === undefined ? null : (
        <footer>
          {agent === undefined ? null : <Chat agent={agent} onLeave={onLeave} />}
          {place === undefined ? null : (
            <Link to="/org/{-$org}/{-$unit}" params={{ org: who.org, unit: place.member.unit }} search={{ person: place.member.id }} className={WAY} onClick={onLeave}>
              <Icon name="org" />
              {t.whoCard.organization}
            </Link>
          )}
        </footer>
      )}
    </div>
  )
}
