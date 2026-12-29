import { useRef, useState, type ComponentType, type ReactNode } from 'react'
import type { ShownAgent } from '@/api/conversationAnswers'
import { useTalkCapabilities, type TalkAccess } from '@/entities/conversation'
import { matchedOf, totalUnread } from '../model/agentFilter'
import { agentKey, NO_PLACE, type PlaceOf } from '../model/place'
import { useKeptTo } from '../model/useKeptTo'
import { useNodeSearch } from '../model/useNodeSearch'
import { OpenAgent, type OnChoose } from './AgentRow'
import type { FilterProps } from './filterProps'
import { ListBody } from './ListBody'
import { Counts, ListHead } from './ListHead'
import { SearchField } from './SearchField'
import '@/shared/ui/theme.css'
import './conversationList.css'

interface Props {
  access: Exclude<TalkAccess, { status: 'none' }>
  /** The screen's heading, which starts the row the filter ends. */
  title?: ReactNode
  /** What stands after the filter, at the end of that row. */
  end?: ReactNode
  /** The conversation to mark when a button opens it in place. */
  current?: ShownAgent | undefined
  /** What choosing an agent does, when it is not opening its page. */
  onChoose?: OnChoose | undefined
  /** Given where the org's chart is read. Without it each row names the team alone. */
  placeOf?: PlaceOf | undefined
  /** The button that keeps the list to some of the units and agents, where the screen has one. */
  Filter?: ComponentType<FilterProps> | undefined
}

const NO_AGENTS: readonly ShownAgent[] = []

/**
 * The list pane: its heading's row and search stand from the start, and under them the rows, their shape while they are read, or why they could not be. The search field keeps its
 * place through all of that, so that what was typed into it while the list was read stays there.
 */
export function AgentList({ access, title, end, current, onChoose, placeOf = NO_PLACE, Filter }: Props) {
  // Not before the list is here: whoever the list is not for (a member the node hosts) is never asked what it can do.
  const { canSearch } = useTalkCapabilities({ enabled: access.status === 'available' })
  // stand-in-ok(device): the words typed in the search of the list
  const [query, setQuery] = useState('')
  const answer = access.status === 'available' ? access.list : undefined
  const agents = answer?.agents ?? NO_AGENTS
  const { orgs, markOf, chosen, choose, keptTo } = useKeptTo(agents, placeOf)
  const search = useNodeSearch(query, canSearch)
  // What the rows were before a search that has not answered (or failed): they stay, and are not emptied for it.
  const lastRows = useRef<readonly ShownAgent[] | undefined>(undefined)
  const isNodeSearch = canSearch && search.status !== 'unsupported'
  const matched = matchedOf({ agents, search, isNodeSearch, query, last: lastRows.current })
  const shown = keptTo(matched)
  if (answer !== undefined && (search.status === 'found' || search.status === 'off')) lastRows.current = matched
  const isEmpty = answer !== undefined && answer.agents.length === 0
  return (
    <>
      <ListHead title={title} end={end}>
        {answer === undefined || isEmpty ? null : <Counts shown={shown} unread={totalUnread(answer)} />}
        {/* A list that could not be read keeps the button in its place. */}
        {Filter === undefined || access.status === 'loading' || isEmpty ? null : <Filter agents={agents} orgs={orgs} placeOf={placeOf} chosen={chosen} onChange={choose} />}
      </ListHead>
      {isEmpty ? null : <SearchField value={query} onChange={setQuery} isNodeSearch={isNodeSearch} />}
      <OpenAgent value={current === undefined ? undefined : agentKey(current)}>
        <ListBody access={access} shown={shown} search={search} query={query} isNodeSearch={isNodeSearch} chosen={chosen} onChange={choose} markOf={markOf} placeOf={placeOf} onChoose={onChoose} />
      </OpenAgent>
    </>
  )
}
