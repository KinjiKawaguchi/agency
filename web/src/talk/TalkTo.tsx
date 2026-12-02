import { Link } from '@tanstack/react-router'
import type { ShownAgent } from '../api/conversationAnswers'
import { useI18n } from '../i18n'
import { NOT_IN_IMAGE } from '../org/exportImage'
import { orgAgentEntry, participantEntry, useTalkableAgents } from './talkTargets'
import '../i18n/areas/talk'

/** "Talk to": opens the conversation with an agent the node lists. Left out of a downloaded chart, where it would do nothing. */
function TalkLink({ agent, className }: { agent: ShownAgent; className: string }) {
  const { t } = useI18n()
  const params = { org: agent.org, team: agent.team, talkWith: agent.talkWith }
  return (
    <Link className={className} to="/talk/$org/$team/$talkWith" params={params} aria-label={t.talk.talkToNamed(agent.label)} {...{ [NOT_IN_IMAGE]: '' }}>
      {t.talk.talkTo}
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
  const agent = talkWith === undefined ? undefined : participantEntry(agents, org, team, talkWith)
  return agent === undefined ? null : <TalkLink agent={agent} className={className} />
}
