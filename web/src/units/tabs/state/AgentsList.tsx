import type { ReactNode } from 'react'
import type { OrgChart } from '../../../api/clientApi'
import { useI18n } from '../../../i18n'
import { ParticipantMark } from '../../../icons/StateMark'
import { Icon } from '../../../icons/Icon'
import { Skeleton } from '../../../shared/Skeleton'
import { agentsUnder } from '../../subtree'
import type { AgentReading } from '../../useAgentStates'
import '../../../i18n/areas/unitState'
import '../../../i18n/areas/talk'

interface Props {
  chart: OrgChart
  unit: string
  readings: ReadonlyMap<string, AgentReading>
  /** The teams are still being read: an agent with no reading yet is not one that has none. */
  isReading: boolean
  /** What stands at the end of an agent's row, by the agent's id: the way to talk to it, when there is one. */
  trailing?: (member: string) => ReactNode
}

const ORDER = { working: 0, idle: 1, away: 2, unknown: 3 } as const

/** The agents of the unit and of the units under it, by what they are doing: the ones working first, then the idle, then the ones not running. */
export function AgentsList({ chart, unit, readings, isReading, trailing }: Props) {
  const { t, fmt } = useI18n()
  const words = t.unitState.agents
  const agents = agentsUnder(chart, unit)
    .map((member, index) => ({ member, index, reading: readings.get(member.id) }))
    .sort((a, b) => (a.reading === undefined ? 4 : ORDER[a.reading.state]) - (b.reading === undefined ? 4 : ORDER[b.reading.state]) || a.index - b.index)
  return (
    <div className="us-col">
      <div className="us-h">{words.title}</div>
      {agents.length === 0 ? (
        <p className="muted">{words.none}</p>
      ) : (
        <ul className="us-agents">
          {agents.map(({ member, reading }) => (
            <li key={member.id} className="us-agent">
              {reading === undefined || reading.state === 'unknown' ? <Icon name="agent" /> : <ParticipantMark who="agent" kind={reading.state} />}
              <div className="us-agent-body">
                <span className="us-name">
                  {member.label}
                  {reading === undefined || reading.state === 'unknown' || reading.state === 'away' || reading.since === undefined ? null : <span className="muted us-time" title={words.since(fmt.dateTime(reading.since))}> {fmt.short(reading.since, t.time.justNow)}</span>}
                </span>
                {reading === undefined ? (
                  isReading ? (
                    <Skeleton kind="short" />
                  ) : (
                    <span className="muted">{words.unreadable}</span>
                  )
                ) : reading.state === 'unknown' ? (
                  <span className="muted">{words.unreadable}</span>
                ) : null}
                {reading === undefined || reading.note === '' ? null : <span className="muted us-note-line">{reading.note}</span>}
              </div>
              {trailing === undefined ? null : trailing(member.id)}
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
