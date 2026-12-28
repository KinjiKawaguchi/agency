import { useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { failureText } from '@/api/failure'
import type { ConversationListAnswer, ShownAgent } from '@/api/conversationAnswers'
import { useTalkCapabilities, type TalkAccess } from '@/entities/conversation'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { PlainButton } from '@/shared/ui/plain-button'
import { NO_FILTER, filterAgents, totalUnread, type AgentFilter } from '../model/agentFilter'
import { groupsOf, type AgentGroup } from '../model/groupsOf'
import { useNodeSearch, wordsOfSearch } from '../model/useNodeSearch'
import { useTalkOrgs } from '../model/useTalkOrgs'
import { AgentRow, type OnChoose } from './AgentRow'
import { Missing } from './Missing'
import { SearchLine } from './SearchLine'
import { TalkHead } from './TalkHead'
import '@/shared/ui/theme.css'
import './conversationList.css'
import '@/i18n/areas/talk'

/** Where an agent's team is in its org, from the top down to the team; nothing where that is not known. */
export type WayOf = (agent: ShownAgent) => readonly string[] | undefined

interface Props {
  /** What choosing an agent does, when it is not opening its page. */
  onChoose?: OnChoose | undefined
  /** Given where the org's chart is read. Without it each row names the team. */
  wayOf?: WayOf | undefined
}

/** What the list pane says while the access is read, when it could not be read (with the way to read it again), and when the list is there. */
export function AgentList({ access, ...rows }: Props & { access: Exclude<TalkAccess, { status: 'none' }> }) {
  const { t } = useI18n()
  const queryClient = useQueryClient()
  if (access.status === 'loading') return <Loading quiet><Skeleton kind="short" /><Skeleton /></Loading>
  if (access.status === 'unknown') return <Failed message={failureText(t, access.error)} onRetry={() => void queryClient.refetchQueries({ predicate: (query) => query.state.status === 'error' })} />
  return <Agents answer={access.list} {...rows} />
}

/** A failed read, as a failure, with the button to read again. */
function Failed({ message, onRetry }: { message: string; onRetry: () => void }) {
  const { t } = useI18n()
  return (
    <div className="empty talk-failed" role="alert">
      <p>{message}</p>
      <PlainButton look="outline" onClick={onRetry}>
        {t.talk.readAgain}
      </PlainButton>
    </div>
  )
}

function Agents({ answer, ...rows }: Props & { answer: ConversationListAnswer }) {
  const { t } = useI18n()
  const { canSearch } = useTalkCapabilities()
  const [filter, setFilter] = useState<AgentFilter>(NO_FILTER)
  // Every org the account belongs to is listed, unless some are chosen (on this screen).
  const { orgs, orgChoice, inShownOrgs, markOf } = useTalkOrgs()
  const search = useNodeSearch(filter.query, canSearch)
  // What the rows were before a search that has not answered (or failed): they stay, and are not emptied for it.
  const lastRows = useRef<readonly ShownAgent[] | undefined>(undefined)
  const agents = inShownOrgs(answer.agents)
  const isNodeSearch = canSearch && search.status !== 'unsupported'
  const named = search.status === 'found' ? inShownOrgs(search.answer.agents) : !isNodeSearch ? undefined : search.status === 'off' ? agents : lastRows.current ?? agents
  // With the node's search the words are the node's to match; a node that does not search keeps the names-and-teams filter on this side. The team chips narrow either.
  const shown = named === undefined ? filterAgents(agents, filter) : filterAgents(named, { ...filter, query: '' }, agents)
  if (search.status === 'found' || search.status === 'off') lastRows.current = shown
  return (
    <>
      <Missing answer={answer} />
      {answer.agents.length === 0 ? (
        // "No agent takes messages" is said only when every team was read: a team that could not be is not one with no agent.
        answer.unavailable.length === 0 ? <p className="muted">{t.talk.empty}</p> : null
      ) : (
        <>
          <TalkHead agents={agents} shown={shown} filter={filter} onChange={setFilter} isNodeSearch={isNodeSearch} unread={totalUnread(answer)} orgs={orgs} orgChoice={orgChoice} />
          {isNodeSearch && wordsOfSearch(filter.query) !== '' ? <SearchLine search={search} /> : null}
          {shown.length === 0 && search.status !== 'searching' && search.status !== 'failed' ? (
            <p className="muted talk-no-match">{t.talk.head.noMatch}</p>
          ) : (
            <ul className="talk-list" aria-label={t.talk.list}>
              {groupsOf(shown).map((group) => (
                <Group key={group.kind} group={group} markOf={markOf} {...rows} />
              ))}
            </ul>
          )}
        </>
      )}
    </>
  )
}

const GROUP_ICONS = { recent: 'clock', others: 'agent' } as const

/** The heading of a group and its agents. All the groups are one list, so the heading is an item of it that is not counted as one. */
function Group({ group, markOf, onChoose, wayOf }: Props & { group: AgentGroup; markOf: ReturnType<typeof useTalkOrgs>['markOf'] }) {
  const { t } = useI18n()
  return (
    <>
      <li className="talk-group" role="presentation">
        <h2>
          <Icon name={GROUP_ICONS[group.kind]} />
          {t.talk.groups[group.kind]}
        </h2>
      </li>
      {group.agents.map((agent) => (
        <AgentRow key={`${agent.org}/${agent.team}/${agent.talkWith}`} agent={agent} orgLabel={markOf(agent)} way={wayOf?.(agent)} onChoose={onChoose} />
      ))}
    </>
  )
}
