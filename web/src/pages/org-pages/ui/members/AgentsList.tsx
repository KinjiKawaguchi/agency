import { failureText } from '@/api/failure'
import { memberNamed, WhoCard } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Face } from '@/people/Face'
import { errorOf } from '@/reading/reading'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { contains } from '../find/pageSearch'
import { NotFound } from '../find/Find'
import { textOf, useChart, usePlaceOf } from './usePlaces'
import '@/i18n/areas/members'

/** The agents of the org as its chart gives them, each with its unit. The chart says nothing of what an agent is doing, so nothing is said of it here. */
export function AgentsList({ org, words }: { org: string; words: string }) {
  const { t } = useI18n()
  const chart = useChart(org, true)
  const placeOf = usePlaceOf(chart)
  if (chart.status === 'unreadable') return <p className="empty" role="alert">{failureText(t, errorOf(chart.failures))}</p>
  if (chart.status !== 'complete') return <Loading quiet><Skeleton kind="short" /></Loading>
  const agents = chart.value.members.filter((one) => one.kind === 'agent').map((agent) => ({ ...agent, place: placeOf(agent) }))
  if (agents.length === 0) return <p className="muted">{t.members.noAgents}</p>
  const shown = agents.filter(({ label, place }) => contains(textOf(label, place), words))
  if (shown.length === 0) return <NotFound />
  return (
    <ul className="mb-list" aria-label={t.members.agents}>
      {shown.map(({ id, label, kind, place }) => (
        <li key={id}>
          <div className="mb-row">
            <WhoCard isPressed side="bottom" className="mb-agent" who={memberNamed(org, { id, label, kind })}>
              <Face label={label} kind="agent" />
              <span className="mb-who">
                <b>{label}</b>
                {place.shown === undefined ? null : <span className="mb-place">{place.shown}</span>}
              </span>
            </WhoCard>
          </div>
        </li>
      ))}
    </ul>
  )
}
