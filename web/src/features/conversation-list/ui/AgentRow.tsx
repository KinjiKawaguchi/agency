import { createContext, useContext, useId } from 'react'
import { Link } from '@tanstack/react-router'
import type { ShownAgent } from '@/api/conversationAnswers'
import { hasUndelivered, Undelivered } from '@/entities/message-delivery'
import { agentNamed, Way, WhoCard, WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { PlainButton } from '@/shared/ui/plain-button'
import { since } from '../model/since'
import { agentKey, type Place } from '../model/place'
import './conversationList.css'
import '@/i18n/areas/talk'

/** What choosing an agent of the list does, when it is not opening its page: the talk window takes the conversation in itself. */
export type OnChoose = (agent: ShownAgent) => void

export const OpenAgent = createContext<string | undefined>(undefined)

interface Props {
  agent: ShownAgent
  /** The agent's org, for an account that belongs to more than one: the way then starts with it. */
  orgLabel: string | undefined
  place: Place
  onChoose: OnChoose | undefined
}

/** A count above this is drawn as "99+" in a row; its name, for a screen reader and for the pointer, keeps the exact number. */
const MOST_SHOWN_UNREAD = 99

function Unread({ count }: { count: number }) {
  const { t, fmt } = useI18n()
  const words = t.desk.inbox.card.newReplies(count)
  return (
    <span className="talk-unread" title={words}>
      <span aria-hidden="true">{count > MOST_SHOWN_UNREAD ? `${fmt.integer(MOST_SHOWN_UNREAD)}+` : fmt.integer(count)}</span>
      <span className="sr-only">{words}</span>
    </span>
  )
}

/** When the last thing was written; the node's time, or that it is not known when it cannot be read. */
function Ago({ at }: { at: string }) {
  const { t, fmt, locale } = useI18n()
  return <span className="talk-ago">{since(at, { fmt, locale, justNow: t.time.justNow, yesterday: t.talk.head.yesterday })}</span>
}

/** The units the agent heads besides its own team. */
function AlsoHeads({ also }: { also: readonly string[] }) {
  const { t, fmt } = useI18n()
  const [first] = also
  if (first === undefined) return null
  return <span className="talk-also">{also.length === 1 ? t.talk.alsoHeads(first) : t.talk.alsoHeadsMany(fmt.integer(also.length))}</span>
}

/** The name and the way to the agent's team under it, and the line the search found. */
function RowWords({ agent, orgLabel, place, state, markId }: Omit<Props, 'onChoose'> & { state: ReturnType<typeof stateOf>; markId: string }) {
  const way = [...(orgLabel === undefined ? [] : [orgLabel]), ...(place.above ?? [] /* stand-in-ok(optional): where the chart names no unit above the team, the way starts at the team */).map((unit) => unit.label), agent.teamLabel]
  return (
    <span className="talk-words">
      <WhoCard who={agentNamed(agent)}>
        <span className="talk-who">
          <WhoFace who={{ name: agent.label, kind: 'agent' }} size="md" state={state} markId={markId} />
          <span className="talk-named">
            <span className="talk-name">{agent.label}</span>
            <span className="talk-under">
              <Way way={way} />
              <AlsoHeads also={place.also} />
            </span>
          </span>
        </span>
      </WhoCard>
      {agent.hit === undefined ? null : <span className="talk-hit">{agent.hit.text.split('\n')[0]}</span>}
    </span>
  )
}

/** A state the node does not give, or does not know, has no mark, never the one for idle. */
const stateOf = (agent: ShownAgent) => (agent.state === 'unknown' ? undefined : agent.state)

/** The delivery warning takes the place of the count or the time at the end of a row. */
export function AgentRow({ agent, orgLabel, place, onChoose }: Props) {
  const { t } = useI18n()
  const markId = useId()
  const open = useContext(OpenAgent)
  const { unread } = agent
  const entry = agent.last ?? agent.hit
  const state = stateOf(agent)
  const named = { className: 'talk-link', 'aria-label': t.talk.open(agent.label), 'aria-describedby': state === undefined ? undefined : markId }
  const inner = (
    <>
      <RowWords agent={agent} orgLabel={orgLabel} place={place} state={state} markId={markId} />
      {hasUndelivered(agent) ? <Undelivered /> : unread !== undefined && unread > 0 ? <Unread count={unread} /> : entry === undefined ? null : <Ago at={entry.at} />}
    </>
  )
  return (
    <li className="talk-row">
      {onChoose === undefined ? (
        <Link {...named} to="/talk/$org/$team/$talkWith" params={{ org: agent.org, team: agent.team, talkWith: agent.talkWith }}>
          {inner}
        </Link>
      ) : (
        <PlainButton {...named} aria-current={open === agentKey(agent) ? 'page' : undefined} look="bare" onClick={() => onChoose(agent)}>
          {inner}
        </PlainButton>
      )}
    </li>
  )
}
