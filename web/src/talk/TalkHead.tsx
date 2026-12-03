import { useId, useState } from 'react'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { IconButton } from '../icons/IconButton'
import type { ShownAgent } from '../api/conversationAnswers'
import { countsOf, teamChoices, type AgentFilter } from './agentFilter'
import { SEARCH_MOST_CHARACTERS } from './useNodeSearch'
import './talk.css'
import '../i18n/areas/core'
import '../i18n/areas/talk'

interface Props {
  /** Every agent the node listed: the choices of teams are theirs. */
  agents: readonly ShownAgent[]
  /** The agents the filter leaves: what the numbers count. */
  shown: readonly ShownAgent[]
  filter: AgentFilter
  onChange: (filter: AgentFilter) => void
  /** The node searches the messages too: the field says so, takes no more than the node does, and the node's answer is what the rows are. */
  isNodeSearch: boolean
  /** The replies not read in the rows shown, as the node counts them; none when the node did not give every count or a team could not be read (a lower bound is not the number). */
  unread: number | undefined
}

/**
 * The head of the list of agents: the search and the choice of teams as icon buttons, the chosen teams as chips that come off, and what is counted as an icon and a number (the
 * agents, and the conversations that wait for a reply). The new replies are counted once the node says which are new.
 */
export function TalkHead({ agents, shown, filter, onChange, isNodeSearch, unread }: Props) {
  const { t, fmt } = useI18n()
  const words = t.talk.head
  const [isSearching, setIsSearching] = useState(false)
  const [isChoosing, setIsChoosing] = useState(false)
  const fieldId = useId()
  const choices = teamChoices(agents)
  const counts = countsOf(shown)
  const toggleTeam = (key: string): void => {
    const teams = new Set(filter.teams)
    if (teams.has(key)) teams.delete(key)
    else teams.add(key)
    onChange({ ...filter, teams })
  }
  const chosen = choices.filter((choice) => filter.teams.has(choice.key))
  // The choices show what is chosen while they are open; the chips stand for it once they are closed.
  const chips = isChoosing ? [] : chosen
  // The words typed narrow the list while the field is closed too, so they are said as a chip that comes off, as a chosen team is.
  const isQueryShown = !isSearching && filter.query.trim() !== ''
  return (
    <div className="talk-bar">
      <div className="talk-tools">
        <IconButton icon="search" aria-expanded={isSearching} aria-controls={fieldId} className={filter.query.trim() === '' ? '' : 'is-on'} onClick={() => setIsSearching(!isSearching)} />
        <IconButton icon="filter" aria-expanded={isChoosing} className={chosen.length === 0 ? '' : 'is-on'} onClick={() => setIsChoosing(!isChoosing)} />
        <ul className="talk-counts">
          <li title={words.agents(counts.agents, fmt.integer(counts.agents))}>
            <Icon name="agent" />
            <span aria-hidden="true">{fmt.integer(counts.agents)}</span>
            <span className="sr-only">{words.agents(counts.agents, fmt.integer(counts.agents))}</span>
          </li>
          {unread === undefined || unread === 0 ? null : (
            <li title={t.desk.inbox.card.newReplies(unread)}>
              <Icon name="chat" />
              <i className="talk-dot" aria-hidden="true" />
              <span aria-hidden="true">{fmt.integer(unread)}</span>
              <span className="sr-only">{t.desk.inbox.card.newReplies(unread)}</span>
            </li>
          )}
          <li title={words.waiting(counts.waiting, fmt.integer(counts.waiting))}>
            <Icon name="clock" />
            <span aria-hidden="true">{fmt.integer(counts.waiting)}</span>
            <span className="sr-only">{words.waiting(counts.waiting, fmt.integer(counts.waiting))}</span>
          </li>
        </ul>
      </div>
      {isSearching ? (
        <input
          id={fieldId}
          className="talk-search"
          type="search"
          autoFocus
          aria-label={t.icons.words.search}
          placeholder={isNodeSearch ? words.searchHintNode : words.searchHint}
          {...(isNodeSearch ? { maxLength: SEARCH_MOST_CHARACTERS } : {})}
          value={filter.query}
          onChange={(event) => onChange({ ...filter, query: event.target.value })}
        />
      ) : null}
      {isChoosing ? (
        <div className="talk-choices" role="group" aria-label={words.teams}>
          {choices.map((choice) => (
            <button key={choice.key} className="talk-choice" type="button" aria-pressed={filter.teams.has(choice.key)} onClick={() => toggleTeam(choice.key)}>
              {choice.label}
            </button>
          ))}
        </div>
      ) : null}
      {chips.length > 0 || isQueryShown ? (
        <div className="talk-applied">
          {isQueryShown ? (
            <button className="talk-chip" type="button" aria-label={words.removeQuery(filter.query.trim())} title={words.removeQuery(filter.query.trim())} onClick={() => onChange({ ...filter, query: '' })}>
              <span>{words.query(filter.query.trim())}</span>
              <Icon name="close" />
            </button>
          ) : null}
          {chips.map((choice) => (
            <button key={choice.key} className="talk-chip" type="button" aria-label={words.removeTeam(choice.label)} title={words.removeTeam(choice.label)} onClick={() => toggleTeam(choice.key)}>
              <span>{choice.label}</span>
              <Icon name="close" />
            </button>
          ))}
        </div>
      ) : null}
    </div>
  )
}
