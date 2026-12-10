import { Link } from '@tanstack/react-router'
import type { MouseEvent } from 'react'
import type { ShownAgent } from '../api/conversationAnswers'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { useTalkWindow } from '../talkwindow/TalkWindowProvider'
import { orgAgentEntry, participantEntry, useTalkableAgents } from './talkTargets'
import '../i18n/areas/talk'

/** "Talk to": opens the conversation with an agent the node lists. */
function TalkLink({ agent, className, isIcon }: { agent: ShownAgent; className: string; isIcon: boolean }) {
  const { t } = useI18n()
  const params = { org: agent.org, team: agent.team, talkWith: agent.talkWith }
  const window = useTalkWindow()
  // Where there is a window the conversation opens in it, and the page stays; a click that asks for another tab or window, and a page that has no window, follow the link to the conversation's page.
  const onClick = (event: MouseEvent<HTMLAnchorElement>): void => {
    if (window === null || event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return
    event.preventDefault()
    window.open(params)
  }
  if (isIcon) {
    // A row that has no room for a word: the icon of talking, with the word and the agent's name as its title and its name.
    return (
      <Link className={`icon-button ${className}`} to="/talk/$org/$team/$talkWith" params={params} onClick={onClick} title={t.talk.talkToNamed(agent.label)} aria-label={t.talk.talkToNamed(agent.label)}>
        <Icon name="chat" />
      </Link>
    )
  }
  return (
    <Link className={className} to="/talk/$org/$team/$talkWith" params={params} onClick={onClick} aria-label={t.talk.talkToNamed(agent.label)}>
      {t.talk.talkTo}
    </Link>
  )
}

/** "Talk to" on an org agent's card of the org chart, only when the node lists that agent of the org. */
export function TalkToOrgAgent({ org, member, className, isIcon = false }: { org: string; member: string; className: string; isIcon?: boolean }) {
  const agent = orgAgentEntry(useTalkableAgents(), org, member)
  return agent === undefined ? null : <TalkLink agent={agent} className={className} isIcon={isIcon} />
}

/** "Talk to" on a team's participant, only when its team's view gives it a `talkWith` and the node lists it. */
export function TalkToParticipant({ org, team, talkWith, className, isIcon = false }: { org: string; team: string; talkWith: string | undefined; className: string; isIcon?: boolean }) {
  const agents = useTalkableAgents()
  const agent = talkWith === undefined ? undefined : participantEntry(agents, org, team, talkWith)
  return agent === undefined ? null : <TalkLink agent={agent} className={className} isIcon={isIcon} />
}
