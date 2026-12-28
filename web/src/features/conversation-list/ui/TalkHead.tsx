import { useId, useState } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import type { Me } from '@/api/clientApi'
import type { ShownAgent } from '@/api/conversationAnswers'
import { OrgFilter } from '@/shared/OrgFilter'
import type { OrgChoice } from '@/shared/orgChoice'
import { PlainButton } from '@/shared/ui/plain-button'
import { PlainInput } from '@/shared/ui/plain-input'
import { countsOf, teamChoices, type AgentFilter } from '../model/agentFilter'
import { SEARCH_MOST_CHARACTERS } from '../model/useNodeSearch'
import './conversationList.css'
import '@/i18n/areas/core'
import '@/i18n/areas/talk'

interface Props {
  /** Every agent the node listed: the choices of teams are theirs. */
  agents: readonly ShownAgent[]
  /** The agents the filter leaves: what the numbers count. */
  shown: readonly ShownAgent[]
  filter: AgentFilter
  onChange: (filter: AgentFilter) => void
  /** The node searches the messages too: the field says so, takes no more than the node does, and the node's answer is what the rows are. */
  isNodeSearch: boolean
  /** The replies not read in the whole list, as the node counts them (`totalUnread`): none when the node did not give every count, a team could not be read, or there are none. */
  unread: number | undefined
  /** The orgs of the account, and the choice of orgs kept for this screen (`useOrgChoice`): none chosen is every org, and the chips of the orgs chosen come off here. */
  orgs: Me['orgs']
  orgChoice: Pick<OrgChoice, 'chosen' | 'choose'>
}

/**
 * The head of the list of agents: the search and the choice of teams as icon buttons, the chosen teams as chips that come off, and what is counted as an icon and a number (the
 * agents, and the conversations that wait for a reply). The new replies are counted once the node says which are new.
 */
export function TalkHead({ agents, shown, filter, onChange, isNodeSearch, unread, orgs, orgChoice }: Props) {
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
  const chosenOrgs = orgs.filter((org) => orgChoice.chosen.includes(org.id))
  // The choices show what is chosen while they are open; the chips stand for it once they are closed.
  const chips = isChoosing ? [] : chosen
  const orgChips = isChoosing ? [] : chosenOrgs
  // The words typed narrow the list while the field is closed too, so they are said as a chip that comes off, as a chosen team is.
  const isQueryShown = !isSearching && filter.query.trim() !== ''
  return (
    <div className="talk-bar">
      <div className="talk-tools">
        <IconButton icon="search" aria-expanded={isSearching} aria-controls={fieldId} className={filter.query.trim() === '' ? '' : 'is-on'} onClick={() => setIsSearching(!isSearching)} />
        <IconButton icon="filter" aria-expanded={isChoosing} className={chosen.length === 0 && chosenOrgs.length === 0 ? '' : 'is-on'} onClick={() => setIsChoosing(!isChoosing)} />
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
        <div className="talk-seek">
          <Icon name="search" />
          <PlainInput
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
        </div>
      ) : null}
      {isChoosing ? <OrgFilter orgs={orgs} chosen={orgChoice.chosen} label={words.orgs} onChoose={orgChoice.choose} /> : null}
      {isChoosing ? (
        <div className="talk-choices" role="group" aria-label={words.teams}>
          {choices.map((choice) => (
            <PlainButton key={choice.key} look="bare" className="talk-choice" aria-pressed={filter.teams.has(choice.key)} onClick={() => toggleTeam(choice.key)}>
              {choice.label}
            </PlainButton>
          ))}
        </div>
      ) : null}
      {orgChips.length > 0 || chips.length > 0 || isQueryShown ? (
        <div className="talk-applied">
          {isQueryShown ? (
            <PlainButton look="bare" className="talk-chip" aria-label={words.removeQuery(filter.query.trim())} title={words.removeQuery(filter.query.trim())} onClick={() => onChange({ ...filter, query: '' })}>
              <span>{words.query(filter.query.trim())}</span>
              <Icon name="close" />
            </PlainButton>
          ) : null}
          {orgChips.map((org) => (
            <PlainButton key={org.id} look="bare" className="talk-chip" aria-label={words.removeOrg(org.label)} title={words.removeOrg(org.label)} onClick={() => orgChoice.choose(orgChoice.chosen.filter((id) => id !== org.id))}>
              <span>{org.label}</span>
              <Icon name="close" />
            </PlainButton>
          ))}
          {chips.map((choice) => (
            <PlainButton key={choice.key} look="bare" className="talk-chip" aria-label={words.removeTeam(choice.label)} title={words.removeTeam(choice.label)} onClick={() => toggleTeam(choice.key)}>
              <span>{choice.label}</span>
              <Icon name="close" />
            </PlainButton>
          ))}
        </div>
      ) : null}
    </div>
  )
}
