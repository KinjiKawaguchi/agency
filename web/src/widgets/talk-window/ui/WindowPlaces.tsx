import type { ShownAgent } from '@/api/conversationAnswers'
import { Way } from '@/entities/participant'
import { AgentList } from '@/features/conversation-list'
import { usePlaceOf, useWayOf } from '@/entities/agent-place'
import type { Available, FrameProps } from './Content'

/** The same charts as the talk page, asked for only when the list or the name is shown. */
export function WindowList({ access, onChoose, current }: { access: Available; onChoose: FrameProps['pick']; current: ShownAgent | undefined }) {
  const placeOf = usePlaceOf(access.list.agents)
  return <AgentList access={access} onChoose={onChoose} placeOf={placeOf} current={current} />
}

export function AgentWay({ agent }: { agent: ShownAgent }) {
  const wayOf = useWayOf([agent])
  return <Way way={wayOf(agent) ?? [agent.teamLabel]} />
}
