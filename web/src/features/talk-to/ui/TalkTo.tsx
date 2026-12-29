import { Link } from '@tanstack/react-router'
import type { ShownAgent } from '@/api/conversationAnswers'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { TALK_ICON } from '@/icons/names'
import { orgAgentEntry, useTalkableAgents, useTalkLink } from '@/entities/conversation'
import '@/i18n/areas/talk'
import './talkTo.css'

/** "Talk to": opens the conversation with an agent the node lists. It is the icon of talking alone, with the word and the agent's name as its title and its name. */
function TalkLink({ agent, className }: { agent: ShownAgent; className: string }) {
  const { t } = useI18n()
  const name = t.talk.talkToNamed(agent.label)
  const link = useTalkLink(agent)
  return (
    <Link className={`icon-button talk-to ${className}`} {...link} title={name} aria-label={name}>
      <Icon name={TALK_ICON} />
    </Link>
  )
}

/** "Talk to" on an org agent's card of the org chart, only when the node lists that agent of the org. */
export function TalkToOrgAgent({ org, member, className }: { org: string; member: string; className: string }) {
  const agent = orgAgentEntry(useTalkableAgents(), org, member)
  return agent === undefined ? null : <TalkLink agent={agent} className={className} />
}
