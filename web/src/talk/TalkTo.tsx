import { Link } from '@tanstack/react-router'
import type { MouseEvent } from 'react'
import type { ShownAgent } from '../api/conversationAnswers'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { TALK_ICON } from '../icons/names'
import { useTalkWindow } from '../talkwindow/TalkWindowProvider'
import { orgAgentEntry, participantEntry, useTalkableAgents } from './talkTargets'
import '../i18n/areas/talk'
import './talkTo.css'

/** "Talk to": opens the conversation with an agent the node lists. It is the icon of talking alone, with the word and the agent's name as its title and its name. */
function TalkLink({ agent, className }: { agent: ShownAgent; className: string }) {
  const { t } = useI18n()
  const name = t.talk.talkToNamed(agent.label)
  const params = { org: agent.org, team: agent.team, talkWith: agent.talkWith }
  const window = useTalkWindow()
  // Where there is a window the conversation opens in it, and the page stays; a click that asks for another tab or window, and a page that has no window, follow the link to the conversation's page.
  const onClick = (event: MouseEvent<HTMLAnchorElement>): void => {
    if (window === null || event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return
    event.preventDefault()
    window.open(params)
  }
  return (
    <Link className={`icon-button talk-to ${className}`} to="/talk/$org/$team/$talkWith" params={params} onClick={onClick} title={name} aria-label={name}>
      <Icon name={TALK_ICON} />
    </Link>
  )
}

/** "Talk to" on an org agent's card of the org chart, only when the node lists that agent of the org. */
export function TalkToOrgAgent({ org, member, className }: { org: string; member: string; className: string }) {
  const agent = orgAgentEntry(useTalkableAgents(), org, member)
  return agent === undefined ? null : <TalkLink agent={agent} className={className} />
}

/** "Talk to" on a team's participant, only when its team's view gives it a `talkWith` and the node lists it. */
export function TalkToParticipant({ org, team, talkWith, className }: { org: string; team: string; talkWith: string | undefined; className: string }) {
  const agents = useTalkableAgents()
  // Stryker disable next-line ConditionalExpression: no listed agent has an undefined `talkWith`, so looking one up by it finds none, as not looking does
  const agent = talkWith === undefined ? undefined : participantEntry(agents, org, team, talkWith)
  return agent === undefined ? null : <TalkLink agent={agent} className={className} />
}
