import { ApiError } from '../api/client'
import { useApi } from '../api/context'
import { failureText } from '../api/failure'
import { aboutQuery, orgDefinitionQuery } from '../api/queries'
import { effortQuery } from '../api/lazyQueries/evaluation'
import { useI18n } from '../i18n'
import { completeOf, errorOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { planOf } from './effort'
import { TeamEffortView, type PlanState } from './TeamEffortView'
import '../i18n/areas/evaluation'

interface Props {
  org: string
  days: number
  teamLabels: ReadonlyMap<string, string>
}

/** Why the effort could not be shown: the node does not serve it (404), could not answer (503), or failed some other way. */
function EffortFailed({ failure }: { failure: Error }) {
  const { t } = useI18n()
  if (failure instanceof ApiError && failure.status === 404) return <p className="empty">{t.evaluation.effort.unavailable}</p>
  return <p className="empty" role="alert">{failure instanceof ApiError && failure.status === 503 ? t.evaluation.effort.couldNotAnswer(failureText(t, failure)) : failureText(t, failure)}</p>
}

/** Where each team's effort goes, by work type, against the plan in the org definition. */
export function EffortSection({ org, days, teamLabels }: Props) {
  const { t } = useI18n()
  const api = useApi()
  // The node says whether it serves this: a node that does not list the capability is not asked.
  const about = useRead(aboutQuery(api))
  const hasEffort = completeOf(about)?.capabilities.includes('effort') === true
  const effort = useRead({ ...effortQuery(api, org, days), enabled: hasEffort })
  const definition = useRead(orgDefinitionQuery(api, org))
  const planFor = (team: string): PlanState => {
    if (definition.status !== 'complete') return definition.status === 'unreadable' ? { kind: 'unreadable' } : { kind: 'loading' }
    const plan = planOf(definition.value, team)
    return plan === undefined ? { kind: 'none' } : { kind: 'stated', plan }
  }
  return (
    <section className="ev-effort">
      <h2 className="sub-head">{t.evaluation.effort.title}</h2>
      <p className="muted ev-lead">{t.evaluation.effort.lead}</p>
      {about.status === 'unreadable' ? (
        <p className="empty" role="alert">{failureText(t, errorOf(about.failures))}</p>
      ) : about.status !== 'complete' ? (
        <p className="muted">{t.evaluation.loading}</p>
      ) : !hasEffort ? (
        <p className="empty">{t.evaluation.effort.unavailable}</p>
      ) : effort.status === 'unreadable' ? (
        <EffortFailed failure={errorOf(effort.failures)} />
      ) : effort.status !== 'complete' ? (
        <p className="muted">{t.evaluation.loading}</p>
      ) : (
        <>
          {effort.value.teams.map((team) => (
            <TeamEffortView key={team.team} org={org} label={teamLabels.get(team.team) ?? team.team} effort={team} plan={planFor(team.team)} days={effort.value.days} />
          ))}
          {(effort.value.unavailable ?? [] /* stand-in-ok(optional): the node leaves the list out when every team answered, in an answer that has come */).map((one) => (
            <section key={one.team} className="ev-team">
              <h3 className="sub-head">{t.evaluation.team(teamLabels.get(one.team) ?? one.team)}</h3>
              <p className="empty">{t.evaluation.teamUnavailable(one.reason)}</p>
            </section>
          ))}
          <p className="muted ev-source">{t.evaluation.effort.source(`/api/orgs/${encodeURIComponent(org)}/effort?days=${days}`)}</p>
        </>
      )}
    </section>
  )
}
