import { useId } from 'react'
import { Link } from '@tanstack/react-router'
import type { ShownAgent } from '@/api/conversationAnswers'
import { Way, WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { placeLabel } from '@/shared/orgMark'
import { PlainButton } from '@/shared/ui/plain-button'
import './conversationList.css'
import '@/i18n/areas/talk'

/** What choosing an agent of the list does, when it is not opening its page: the talk window takes the conversation in itself. */
export type OnChoose = (agent: ShownAgent) => void

interface Props {
  agent: ShownAgent
  /** The agent's org, for an account that belongs to more than one: the row then says whose team it is, as a card of the inbox does. */
  orgLabel: string | undefined
  /** Where the agent's team is in its org, from the top down to the team. None where that is not known: the row then names the team. */
  way: readonly string[] | undefined
  onChoose: OnChoose | undefined
}

/** A count above this is drawn as "99+" in a row; its name, for a screen reader and for the pointer, keeps the exact number. */
const MOST_SHOWN_UNREAD = 99

function Unread({ count }: { count: number }) {
  const { t, fmt } = useI18n()
  const words = t.desk.inbox.card.newReplies(count)
  return (
    <span className="talk-unread" title={words}>
      <Icon name="chat" />
      <i className="talk-dot" aria-hidden="true" />
      <span aria-hidden="true">{count > MOST_SHOWN_UNREAD ? `${fmt.integer(MOST_SHOWN_UNREAD)}+` : fmt.integer(count)}</span>
      <span className="sr-only">{words}</span>
    </span>
  )
}

/** The name, where the agent is, and what was last written: the entry the search found, else the last one. */
function RowWords({ agent, orgLabel, way }: Omit<Props, 'onChoose'>) {
  const { t, fmt } = useI18n()
  const entry = agent.hit ?? agent.last
  // The time the node gave, or that it is not known when it cannot be read.
  const when = entry === undefined ? t.talk.noConversation : fmt.isTime(entry.at) ? t.talk.last(entry.kind, fmt.relative(entry.at, t.time.justNow)) : t.time.unknown
  const team = t.talk.team(orgLabel === undefined ? agent.teamLabel : placeLabel(orgLabel, agent.teamLabel, true))
  return (
    <span className="talk-words">
      <span className="talk-name">{agent.label}</span>
      {way === undefined ? (
        <span className="talk-team" title={team}>
          {team}
        </span>
      ) : (
        <span className="talk-team">
          <Way way={orgLabel === undefined ? way : [orgLabel, ...way]} />
        </span>
      )}
      {agent.isAwaitingReply ? <span className="talk-awaiting">{t.talk.awaitingReply}</span> : null}
      {agent.hit === undefined ? null : <span className="talk-hit">{agent.hit.text}</span>}
      <span className="talk-last">{when}</span>
    </span>
  )
}

/** An agent of the list. What it is doing is a mark and no word (its own conversation says it in words); a state the node does not give, or does not know, has no mark, never the one for idle. */
export function AgentRow({ agent, orgLabel, way, onChoose }: Props) {
  const { t } = useI18n()
  const markId = useId()
  const { unread } = agent
  const state = agent.state === 'unknown' ? undefined : agent.state
  const named = { className: 'talk-link', 'aria-label': t.talk.open(agent.label), 'aria-describedby': state === undefined ? undefined : markId }
  const inner = (
    <>
      <WhoFace who={{ name: agent.label, kind: 'agent' }} size="md" state={state} markId={markId} />
      <RowWords agent={agent} orgLabel={orgLabel} way={way} />
      {unread !== undefined && unread > 0 ? <Unread count={unread} /> : null}
    </>
  )
  return (
    <li className="talk-row">
      {onChoose === undefined ? (
        <Link {...named} to="/talk/$org/$team/$talkWith" params={{ org: agent.org, team: agent.team, talkWith: agent.talkWith }}>
          {inner}
        </Link>
      ) : (
        <PlainButton {...named} look="bare" onClick={() => onChoose(agent)}>
          {inner}
        </PlainButton>
      )}
    </li>
  )
}
