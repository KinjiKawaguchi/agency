// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery, useQueryClient, type UseQueryResult } from '@tanstack/react-query'
import { useId, useRef, useState } from 'react'
import { Link, Outlet, useParams } from '@tanstack/react-router'
import { useApi } from '../api/context'
import { failureText } from '../api/failure'
import type { ConversationListAnswer, ShownAgent } from '../api/conversationAnswers'
import { conversationsQuery } from '../api/queries'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { StateMark } from '../icons/StateMark'
import { Face } from '../people/Face'
import { Loading, Skeleton } from '../shared/Skeleton'
import { NO_FILTER, filterAgents, totalUnread, type AgentFilter } from './agentFilter'
import { TalkHead } from './TalkHead'
import { useNodeSearch, wordsOfSearch, type NodeSearch } from './useNodeSearch'
import { useTalkCapabilities } from './useTalkCapabilities'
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
  const list = useQuery({ ...conversationsQuery(api), enabled: access.status === 'available' })
  const isOpen = useParams({ strict: false }).talkWith !== undefined
  // Nothing is offered to choose from a list that has no agent, that is being read, or that was not read.
  const hasAgents = list.data !== undefined && list.data.agents.length > 0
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
function ListPane({ access, list }: { access: Exclude<TalkAccess, { status: 'none' }>; list: UseQueryResult<ConversationListAnswer> }) {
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

function Agents({ list }: { list: UseQueryResult<ConversationListAnswer> }) {
  const { t } = useI18n()
  const { canSearch } = useTalkCapabilities()
  const [filter, setFilter] = useState<AgentFilter>(NO_FILTER)
  const search = useNodeSearch(filter.query, canSearch)
  // What the rows were before a search that has not answered (or failed): they stay, and are not emptied for it.
  const lastRows = useRef<readonly ShownAgent[] | undefined>(undefined)
  if (list.data === undefined) return list.error === null ? <Loading quiet><Skeleton kind="short" /><Skeleton /></Loading> : <Failed message={failureText(t, list.error)} onRetry={() => void list.refetch()} />
  const agents = list.data.agents
  const isNodeSearch = canSearch && search.status !== 'unsupported'
  const named = search.status === 'found' ? search.answer.agents : !isNodeSearch ? undefined : search.status === 'off' ? agents : lastRows.current ?? agents
  // With the node's search the words are the node's to match; a node that does not search keeps the names-and-teams filter on this side. The team chips narrow either.
  const shown = named === undefined ? filterAgents(agents, filter) : filterAgents(named, { ...filter, query: '' }, agents)
  if (search.status === 'found' || search.status === 'off') lastRows.current = shown
  return (
    <>
      <Missing answer={list.data} />
      {agents.length === 0 ? (
        // "No agent takes messages" is said only when every team was read: a team that could not be is not one with no agent.
        list.data.unavailable.length === 0 ? <p className="muted">{t.talk.empty}</p> : null
      ) : (
        <>
          <TalkHead agents={agents} shown={shown} filter={filter} onChange={setFilter} isNodeSearch={isNodeSearch} unread={totalUnread(list.data)} />
          {isNodeSearch && wordsOfSearch(filter.query) !== '' ? <SearchLine search={search} /> : null}
          {shown.length === 0 && search.status !== 'searching' && search.status !== 'failed' ? (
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

/** What the search says under the head: that it is searching, or why it could not, and that the rows below are from before. Its line is kept while words are typed, so the rows do not move when it speaks. */
function SearchLine({ search }: { search: NodeSearch }) {
  const { t } = useI18n()
  return (
    <div className="talk-search-line">
      {search.status === 'searching' ? (
        <p className="muted talk-searching" role="status">
          {t.talk.head.searching}
        </p>
      ) : null}
      {search.status === 'failed' ? (
        <p className="talk-search-failed" role="alert">
          {t.talk.head.searchFailed(failureText(t, search.error))} {t.talk.head.searchBefore}{' '}
          <button className="btn small" type="button" onClick={search.retry}>
            {t.talk.head.searchAgain}
          </button>
        </p>
      ) : null}
    </div>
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

/** A count above this is drawn as "99+" in a row; its name, for a screen reader and for the pointer, keeps the exact number. */
const MOST_SHOWN_UNREAD = 99

function AgentRow({ agent }: { agent: ShownAgent }) {
  const { t, fmt } = useI18n()
  const markId = useId()
  // A list shows what an agent is doing as a mark and no word (its own conversation says it in words); a state the node does not give has no mark, never one for idle.
  const state = agent.state === 'working' || agent.state === 'idle' || agent.state === 'away' ? agent.state : undefined
  const unread = agent.unread !== undefined && agent.unread > 0 ? agent.unread : undefined
  // The time of an entry the node gave, or that it is not known when it cannot be read; the entry shown is the hit when the search found one, else the last.
  const when = (entry: { kind: Parameters<typeof t.talk.last>[0]; at: string }): string => (fmt.isTime(entry.at) ? t.talk.last(entry.kind, fmt.relative(entry.at, t.time.justNow)) : t.time.unknown)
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
        {unread === undefined ? null : (
          <span className="talk-unread" title={t.desk.inbox.card.newReplies(unread)}>
            <Icon name="chat" />
            <i className="talk-dot" aria-hidden="true" />
            <span aria-hidden="true">{unread > MOST_SHOWN_UNREAD ? `${fmt.integer(MOST_SHOWN_UNREAD)}+` : fmt.integer(unread)}</span>
            <span className="sr-only">{t.desk.inbox.card.newReplies(unread)}</span>
          </span>
        )}
        {agent.isAwaitingReply ? <span className="talk-awaiting">{t.talk.awaitingReply}</span> : null}
        {agent.hit === undefined ? null : <span className="talk-hit">{agent.hit.text}</span>}
        <span className="muted talk-last">{agent.hit !== undefined ? when(agent.hit) : agent.last === undefined ? t.talk.noConversation : when(agent.last)}</span>
      </Link>
    </li>
  )
}
