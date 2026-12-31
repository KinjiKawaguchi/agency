import { memberNamed, WhoCard, WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { errorOf } from '@/reading/reading'
import { Fold } from '@/shared/ui/fold'
import { useTeams } from '@/teams/useTeams'
import { ReadFailed, useReadAgain } from '@/widgets/page-rows'
import { contains } from '../find/pageSearch'
import { NotFound } from '../find/Find'
import { statesOf, type AgentFilter } from './agentStates'
import { RowsLoading } from './MembersLoading'
import { PlaceLine, placeIn, textOf, useChart } from './usePlaces'
import '@/i18n/areas/members'

/**
 * The agents of the org as its chart gives them, each with its unit. What one is doing is a mark at its face, as its team's view tells it: one whose team was not read has no mark, and is
 * found under no filter but the one for all.
 */
export function AgentsList({ org, words, filter }: { org: string; words: string; filter: AgentFilter }) {
  const { t } = useI18n()
  const chart = useChart(org, true)
  const readAgain = useReadAgain(['org-chart'])
  const states = statesOf(useTeams().teams, org)
  if (chart.status === 'unreadable') return <ReadFailed error={errorOf(chart.failures)} onRetry={readAgain} />
  if (chart.status !== 'complete') return <RowsLoading />
  const agents = chart.value.members.filter((one) => one.kind === 'agent').map((agent) => ({ ...agent, place: placeIn(chart.value, { member: agent.id, unit: agent.unit }), state: states.get(agent.id) }))
  if (agents.length === 0) return <p className="muted">{t.members.noAgents}</p>
  const isShown = ({ label, place, state }: (typeof agents)[number]) => (filter === 'all' || state === filter) && contains(textOf(label, place), words)
  return (
    <>
      <ul className="mb-list" aria-label={t.members.agents}>
        {agents.map((agent) => (
          <li key={agent.id} aria-hidden={!isShown(agent) || undefined}>
            <Fold isOpen={isShown(agent)}>
              <div className="mb-row" data-hover-card-name>
                <WhoFace who={{ name: agent.label, kind: 'agent' }} size="md" state={agent.state} />
                <span className="mb-who">
                  <b>
                    <WhoCard isPressed side="bottom" className="mb-row-open" who={memberNamed(org, agent, agent.state)}>
                      {agent.label}
                    </WhoCard>
                  </b>
                  <PlaceLine place={agent.place} />
                </span>
              </div>
            </Fold>
          </li>
        ))}
      </ul>
      {agents.some(isShown) ? null : <NotFound />}
    </>
  )
}
