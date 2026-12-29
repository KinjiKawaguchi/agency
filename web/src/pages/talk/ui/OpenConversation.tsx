import { participantEntry, useTalkableAgents } from '@/entities/conversation'
import { ConversationPage } from '@/features/conversation'
import { useWayOf } from '@/features/conversation-list'

/** The conversation open on the talk page, with where the agent is in the org from the chart the list reads. */
export function OpenConversation(place: { org: string; team: string; talkWith: string }) {
  const agent = participantEntry(useTalkableAgents(), place.org, place.team, place.talkWith)
  const wayOf = useWayOf(agent === undefined ? undefined : [agent])
  return <ConversationPage {...place} way={agent === undefined ? undefined : wayOf(agent)} />
}
