import type { ShownAgent } from '@/api/conversationAnswers'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { groupsOf, type AgentGroup } from '../model/groupsOf'
import type { PlaceOf } from '../model/place'
import { AgentRow, type OnChoose } from './AgentRow'
import '@/i18n/areas/talk'

interface Props {
  agents: readonly ShownAgent[]
  markOf: (agent: Pick<ShownAgent, 'org'>) => string | undefined
  placeOf: PlaceOf
  onChoose: OnChoose | undefined
}

const GROUP_ICONS = { recent: 'clock', others: 'agent' } as const

/** The agents in their groups, as one list: the heading of a group is an item of it that is not counted as one. */
export function Rows({ agents, ...rows }: Props) {
  const { t } = useI18n()
  return (
    <ul className="talk-list" aria-label={t.talk.list}>
      {groupsOf(agents).map((group) => (
        <Group key={group.kind} group={group} {...rows} />
      ))}
    </ul>
  )
}

function Group({ group, markOf, placeOf, onChoose }: Omit<Props, 'agents'> & { group: AgentGroup }) {
  const { t } = useI18n()
  return (
    <>
      <li className="talk-group" role="presentation">
        <h2>
          <Icon name={GROUP_ICONS[group.kind]} />
          {t.talk.groups[group.kind]}
        </h2>
      </li>
      {group.agents.map((agent) => (
        <AgentRow key={`${agent.org}/${agent.team}/${agent.talkWith}`} agent={agent} orgLabel={markOf(agent)} place={placeOf(agent)} onChoose={onChoose} />
      ))}
    </>
  )
}
