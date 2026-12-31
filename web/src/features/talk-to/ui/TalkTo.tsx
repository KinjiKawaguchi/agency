import { Link } from '@tanstack/react-router'
import type { ShownAgent } from '@/api/conversationAnswers'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { TALK_ICON } from '@/icons/names'
import { orgAgentEntry, useTalkableAgents, useTalkLink } from '@/entities/conversation'
import { onDemand } from '@/shared/lib/loading'
import { plainLook } from '@/shared/ui/plain-button'
import '@/shared/ui/theme.css'
import '@/i18n/areas/orgUnits'
import './talkTo.css'

/** The destination's words can arrive as the link comes into use. */
const talkWords = onDemand(() => import('@/i18n/areas/talk'))
const warmTalkWords = () => void talkWords.load().catch(() => undefined)
const approach = { onPointerEnter: warmTalkWords, onFocus: warmTalkWords }

/** "Talk to": opens the conversation with an agent the node lists. It is the icon of talking alone, with the word and the agent's name as its title and its name. */
function TalkLink({ agent, className }: { agent: ShownAgent; className: string }) {
  const { t } = useI18n()
  const name = t.orgUnits.talkToNamed(agent.label)
  const link = useTalkLink(agent)
  return (
    <Link className={`icon-button talk-to ${className}`} {...link} {...approach} title={name} aria-label={name}>
      <Icon name={TALK_ICON} />
    </Link>
  )
}

/** "Talk to" over an org agent's page: an outlined button with the icon and the word, only when the node lists that agent of the org. */
function NamedTalkLink({ agent, className }: { agent: ShownAgent; className: string }) {
  const { t } = useI18n()
  const name = t.orgUnits.talkToNamed(agent.label)
  const link = useTalkLink(agent)
  return (
    <Link className={plainLook('outline', className)} {...link} {...approach} title={name} aria-label={name}>
      <Icon name={TALK_ICON} />
      <span>{t.nav.talk}</span>
    </Link>
  )
}

/** "Talk to" an org agent, by the id the org gives it. `isNamed` puts the word beside the icon. */
export function TalkToOrgAgent({ org, member, className, isNamed = false }: { org: string; member: string; className: string; isNamed?: boolean }) {
  const agent = orgAgentEntry(useTalkableAgents(), org, member)
  if (agent === undefined) return null
  return isNamed ? <NamedTalkLink agent={agent} className={className} /> : <TalkLink agent={agent} className={className} />
}
