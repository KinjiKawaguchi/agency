import { useQuery } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { Link } from '@tanstack/react-router'
import { useApi } from '../api/context'
import { failureText } from '../api/failure'
import type { ConversationListAnswer, ShownAgent } from '../api/conversationAnswers'
import { conversationsQuery } from '../api/queries'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { Face } from '../people/Face'
import { Loading, Skeleton } from '../shared/Skeleton'
import { NO_FILTER, filterAgents, type AgentFilter } from './agentFilter'
import { presenceOf } from './presence'
import { TalkHead } from './TalkHead'
import { useNodeSearch } from './useNodeSearch'
import { useTalkCapabilities } from './useTalkCapabilities'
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
  const { canSearch } = useTalkCapabilities()
  const [filter, setFilter] = useState<AgentFilter>(NO_FILTER)
  const search = useNodeSearch(filter.query, canSearch)
  // What the rows were before a search that has not answered (or failed): they stay, and are not emptied for it.
  const lastRows = useRef<readonly ShownAgent[] | undefined>(undefined)
  if (list.data === undefined) return list.error === null ? <Loading quiet><Skeleton kind="short" /><Skeleton /></Loading> : <p className="empty" role="alert">{failureText(t, list.error)}</p>
  const agents = list.data.agents
  const named = search.status === 'found' ? search.answer.agents : canSearch && search.status === 'off' ? agents : canSearch ? lastRows.current ?? agents : undefined
  // With the node's search the words are the node's to match; a node that does not search keeps the names-and-teams filter on this side. The team chips narrow either.
  const shown = named === undefined ? filterAgents(agents, filter) : filterAgents(named, { ...filter, query: '' }, agents)
  if (search.status === 'found' || search.status === 'off') lastRows.current = shown
  const counts = shown.map((agent) => agent.unread)
  const unread = list.data.unavailable.length === 0 && counts.length > 0 && counts.every((count): count is number => count !== undefined) ? counts.reduce((sum, count) => sum + count, 0) : undefined
  return (
    <>
      <Missing answer={list.data} />
      {agents.length === 0 ? (
        // "No agent takes messages" is said only when every team was read: a team that could not be is not one with no agent.
        list.data.unavailable.length === 0 ? <p className="muted">{t.talk.empty}</p> : null
      ) : (
        <>
          <TalkHead agents={agents} shown={shown} filter={filter} onChange={setFilter} isNodeSearch={canSearch} unread={unread} />
          {search.status === 'searching' ? (
            <p className="muted talk-searching" role="status">
              {t.talk.head.searching}
            </p>
          ) : null}
          {search.status === 'failed' ? (
            <p className="talk-search-failed" role="alert">
              {t.talk.head.searchFailed}{' '}
              <button className="btn small" type="button" onClick={search.retry}>
                {t.talk.head.searchAgain}
              </button>
            </p>
          ) : null}
          {shown.length === 0 && search.status !== 'searching' && search.status !== 'failed' ? (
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
  const presence = presenceOf(agent.state)
  const unread = agent.unread !== undefined && agent.unread > 0 ? agent.unread : undefined
  return (
    <li className="talk-row">
      <Link className="talk-link" to="/talk/$org/$team/$talkWith" params={{ org: agent.org, team: agent.team, talkWith: agent.talkWith }} aria-label={t.talk.open(agent.label)}>
        <Face label={agent.label} kind="agent" size="md" {...(presence === undefined ? {} : { state: presence })} />
        <span className="talk-name">{agent.label}</span>
        <span className="muted talk-team">{t.talk.team(agent.teamLabel)}</span>
        {agent.state === 'working' || agent.state === 'idle' || agent.state === 'away' ? <span className="talk-state">{t.talk.states[agent.state]}</span> : null}
        {unread === undefined ? null : (
          <span className="talk-unread" title={t.desk.inbox.card.newReplies(unread)}>
            <Icon name="chat" />
            <i className="talk-dot" aria-hidden="true" />
            <span aria-hidden="true">{fmt.integer(unread)}</span>
            <span className="sr-only">{t.desk.inbox.card.newReplies(unread)}</span>
          </span>
        )}
        {agent.isAwaitingReply ? <span className="talk-awaiting">{t.talk.awaitingReply}</span> : null}
        {agent.hit === undefined ? null : <span className="talk-hit">{agent.hit.text}</span>}
        <span className="muted talk-last">
          {agent.hit !== undefined
            ? t.talk.last(agent.hit.kind, fmt.relative(agent.hit.at, t.time.justNow))
            : agent.last === undefined
              ? t.talk.noConversation
              : t.talk.last(agent.last.kind, fmt.relative(agent.last.at, t.time.justNow))}
        </span>
      </Link>
    </li>
  )
}
