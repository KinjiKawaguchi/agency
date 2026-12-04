import { useQueryClient } from '@tanstack/react-query'
import { useId, useState } from 'react'
import { Link, Outlet, useParams } from '@tanstack/react-router'
import { useApi } from '../api/context'
import { failureText } from '../api/failure'
import type { ConversationListAnswer, ShownAgent } from '../api/conversationAnswers'
import { conversationsQuery } from '../api/queries'
import { useI18n } from '../i18n'
import { StateMark } from '../icons/StateMark'
import { Face } from '../people/Face'
import { errorOf, type Reading } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { Loading, Skeleton } from '../shared/Skeleton'
import { NO_FILTER, filterAgents, type AgentFilter } from './agentFilter'
import { TalkHead } from './TalkHead'
import { useTalkAccess, type TalkAccess } from './useTalkAccess'
import './talk.css'
import '../i18n/areas/talk'

/**
 * The talk screen: the agents one can talk to, newest conversation first, as the list beside the open conversation (a phone shows one of the two: the list, and the
 * conversation once one is open). The space of both is kept while the list is read or cannot be, and what stands in each says only what is known: nothing asks to
 * choose before the agents are known.
 */
export function TalkPage() {
  const { t } = useI18n()
  const access = useTalkAccess()
  if (access.status === 'none') return <p className="empty">{t.talk.unavailable}</p>
  return <Split access={access} />
}

function Split({ access }: { access: Exclude<TalkAccess, { status: 'none' }> }) {
  const { t } = useI18n()
  const api = useApi()
  const list = useRead({ ...conversationsQuery(api), enabled: access.status === 'available' })
  const isOpen = useParams({ strict: false }).talkWith !== undefined
  // Nothing is offered to choose from a list that has no agent, that is being read, or that was not read.
  const hasAgents = list.status === 'complete' && list.value.agents.length > 0
  return (
    <div className="talk-split" data-open={isOpen ? '' : undefined}>
      <h1 className="sr-only">{t.talk.title}</h1>
      <p className="sr-only">{t.talk.lead}</p>
      <section className="talk-list-pane">
        <ListPane access={access} list={list} />
      </section>
      <section className="talk-detail">
        {isOpen ? (
          <>
            <Link className="talk-back" to="/talk">
              <span aria-hidden="true">‹ </span>
              {t.talk.back}
            </Link>
            {access.status === 'available' ? <Outlet /> : access.status === 'loading' ? <Loading><Skeleton kind="title" /><Skeleton /></Loading> : null}
          </>
        ) : hasAgents ? (
          <p className="muted talk-choose">{t.talk.choose}</p>
        ) : null}
      </section>
    </div>
  )
}

/** What the list pane says while the access is read, when it could not be read (with the way to read it again), and when the list is there. */
function ListPane({ access, list }: { access: Exclude<TalkAccess, { status: 'none' }>; list: Reading<ConversationListAnswer> }) {
  const { t } = useI18n()
  const queryClient = useQueryClient()
  if (access.status === 'loading') return <Loading quiet><Skeleton kind="short" /><Skeleton /></Loading>
  if (access.status === 'unknown') return <Failed message={failureText(t, access.error)} onRetry={() => void queryClient.refetchQueries({ predicate: (query) => query.state.status === 'error' })} />
  return <Agents list={list} />
}

/** A failed read, as a failure, with the button to read again. */
function Failed({ message, onRetry }: { message: string; onRetry: () => void }) {
  const { t } = useI18n()
  return (
    <div className="empty talk-failed" role="alert">
      <p>{message}</p>
      <button className="btn" type="button" onClick={onRetry}>
        {t.talk.readAgain}
      </button>
    </div>
  )
}

function Agents({ list }: { list: Reading<ConversationListAnswer> }) {
  const { t } = useI18n()
  const api = useApi()
  const queryClient = useQueryClient()
  const [filter, setFilter] = useState<AgentFilter>(NO_FILTER)
  if (list.status === 'unreadable') return <Failed message={failureText(t, errorOf(list.failures))} onRetry={() => void queryClient.refetchQueries({ queryKey: conversationsQuery(api).queryKey, exact: true })} />
  if (list.status !== 'complete') return <Loading quiet><Skeleton kind="short" /><Skeleton /></Loading>
  const answer = list.value
  const shown = filterAgents(answer.agents, filter)
  return (
    <>
      <Missing answer={answer} />
      {answer.agents.length === 0 ? (
        // "No agent takes messages" is said only when every team was read: a team that could not be is not one with no agent.
        answer.unavailable.length === 0 ? <p className="muted">{t.talk.empty}</p> : null
      ) : (
        <>
          <TalkHead agents={answer.agents} shown={shown} filter={filter} onChange={setFilter} />
          {shown.length === 0 ? (
            <p className="muted">{t.talk.head.noMatch}</p>
          ) : (
            <ul className="talk-list" aria-label={t.talk.list}>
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
    <div className="talk-rule talk-missing" role="status">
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
        <span className="muted talk-last">{agent.last === undefined ? t.talk.noConversation : fmt.isTime(agent.last.at) ? t.talk.last(agent.last.kind, fmt.relative(agent.last.at, t.time.justNow)) : t.time.unknown}</span>
      </Link>
    </li>
  )
}
