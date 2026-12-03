import { useQuery } from '@tanstack/react-query'
import { useId, useState } from 'react'
import { Link } from '@tanstack/react-router'
import { useApi } from '../api/context'
import { failureText } from '../api/failure'
import type { ConversationListAnswer, ShownAgent } from '../api/conversationAnswers'
import { conversationsQuery } from '../api/queries'
import { useI18n } from '../i18n'
import { StateMark } from '../icons/StateMark'
import { Face } from '../people/Face'
import { Loading, Skeleton } from '../shared/Skeleton'
import { NO_FILTER, filterAgents, type AgentFilter } from './agentFilter'
import { TalkHead } from './TalkHead'
import { useTalkAccess } from './useTalkAccess'
import './talk.css'
import '../i18n/areas/talk'

/** The agents one can talk to, newest conversation first: each opens its conversation. */
export function TalkPage() {
  const { t } = useI18n()
  const access = useTalkAccess()
  if (access.status === 'loading') return <Loading><Skeleton kind="short" /></Loading>
  if (access.status === 'unknown') return <p className="empty" role="alert">{failureText(t, access.error)}</p>
  if (access.status === 'none') return <p className="empty">{t.talk.unavailable}</p>
  return (
    <>
      <h1 className="page-title">{t.talk.title}</h1>
      <p className="muted talk-lead">{t.talk.lead}</p>
      <Agents />
    </>
  )
}

function Agents() {
  const { t } = useI18n()
  const api = useApi()
  const list = useQuery(conversationsQuery(api))
  const [filter, setFilter] = useState<AgentFilter>(NO_FILTER)
  if (list.data === undefined) return list.error === null ? <Loading quiet><Skeleton kind="short" /><Skeleton /></Loading> : <p className="empty" role="alert">{failureText(t, list.error)}</p>
  const shown = filterAgents(list.data.agents, filter)
  return (
    <>
      <Missing answer={list.data} />
      {list.data.agents.length === 0 ? (
        // "No agent takes messages" is said only when every team was read: a team that could not be is not one with no agent.
        list.data.unavailable.length === 0 ? <p className="muted">{t.talk.empty}</p> : null
      ) : (
        <>
          <TalkHead agents={list.data.agents} shown={shown} filter={filter} onChange={setFilter} />
          {shown.length === 0 ? (
            <p className="muted">{t.talk.head.noMatch}</p>
          ) : (
            <ul className="card talk-list" aria-label={t.talk.list}>
              {shown.map((agent) => (
                <AgentRow key={`${agent.org}/${agent.team}/${agent.talkWith}`} agent={agent} />
              ))}
            </ul>
          )}
        </>
      )}
    </>
  )
}

function Missing({ answer }: { answer: ConversationListAnswer }) {
  const { t } = useI18n()
  if (answer.unavailable.length === 0) return null
  return (
    <div className="talk-missing" role="status">
      <p>{t.talk.teamsMissing}</p>
      <ul>
        {answer.unavailable.map((one) => (
          <li key={`${one.org}/${one.team}`}>{t.talk.missing(one.org, one.team)}</li>
        ))}
      </ul>
    </div>
  )
}

function AgentRow({ agent }: { agent: ShownAgent }) {
  const { t, fmt } = useI18n()
  const markId = useId()
  // A list shows what an agent is doing as a mark and no word (its own conversation says it in words); a state the node does not give has no mark, never one for idle.
  const state = agent.state === 'working' || agent.state === 'idle' || agent.state === 'away' ? agent.state : undefined
  return (
    <li className="talk-row">
      <Link className="talk-link" to="/talk/$org/$team/$talkWith" params={{ org: agent.org, team: agent.team, talkWith: agent.talkWith }} aria-label={t.talk.open(agent.label)} aria-describedby={state === undefined ? undefined : markId}>
        <span className={`talk-face${state === 'away' ? ' is-away' : ''}`}>
          <Face label={agent.label} kind="agent" size="md" />
          {state === undefined ? null : (
            <span id={markId} className="talk-mark">
              <StateMark kind={state} />
            </span>
          )}
        </span>
        <span className="talk-name">{agent.label}</span>
        <span className="muted talk-team">{t.talk.team(agent.teamLabel)}</span>
        {agent.isAwaitingReply ? <span className="talk-awaiting">{t.talk.awaitingReply}</span> : null}
        <span className="muted talk-last">{agent.last === undefined ? t.talk.noConversation : t.talk.last(agent.last.kind, fmt.relative(agent.last.at, t.time.justNow))}</span>
      </Link>
    </li>
  )
}
