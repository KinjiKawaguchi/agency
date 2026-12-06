import { useQueryClient } from '@tanstack/react-query'
import type { Kpi } from '../../../../../bindings/Kpi'
import type { Target } from '../../../../../bindings/Target'
import type { OrgChart } from '../../../api/clientApi'
import { useApi } from '../../../api/context'
import { failureText } from '../../../api/failure'
import { orgDefinitionQuery } from '../../../api/queries'
import { useI18n } from '../../../i18n'
import { readAgain } from '../../../reading/readAgain'
import { useRead } from '../../../reading/useRead'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import { useShownTarget } from '../goal/shownTarget'
import { projectAims, type ProjectAim } from './projectAim'
import '../../../i18n/areas/unitGoal'
import '../../../i18n/areas/unitTasks'

interface AimPropertyProps {
  org: string
  chart: OrgChart
  /** The team that answers for the project: its unit is the one whose targets the project aims at. */
  team: string
  /** The project's item reference, which an aim names whole. */
  epic: string
  /** The team's unit as the page names it. */
  teamName: string
  /** Whether the page is the team's own unit's, where the unit is "this unit". */
  isTeamsPage: boolean
}

/**
 * What the project aims at: each KPI the team's plan names for it, with the target the team's own unit has for that KPI. The aims are in the org definition, read here;
 * the targets are the chart's, which the page has read, and so is each KPI a target names (the others are the definition's). A read not answered yet is a bar, and
 * one that failed says so with a way to read again, never "no aim".
 */
export function AimProperty({ org, chart, team, epic, teamName, isTeamsPage }: AimPropertyProps) {
  const api = useApi()
  const { t } = useI18n()
  const text = t.unitTasks.detail
  const queryClient = useQueryClient()
  const definition = orgDefinitionQuery(api, org)
  const read = useRead(definition)
  if (read.status === 'unreadable') {
    const reason = read.failures.map((failure) => (failure.cause instanceof Error ? failureText(t, failure.cause) : failure.why)).join(' ')
    return (
      <div role="alert" className="ut-aim-failed">
        <p>{text.aimUnread(reason)}</p>
        <button type="button" className="btn small" onClick={() => void readAgain(queryClient, definition.queryKey)}>{text.readAgain}</button>
      </div>
    )
  }
  // Not read yet (a read asked again from the button above starts over, and is not read yet until it answers or fails again), or not whole: a bar, never "no aim".
  if (read.status !== 'complete') return <Loading quiet><Skeleton kind="short" /></Loading>
  const aims = projectAims(read.value, chart, team, epic)
  if (aims.length === 0) return <>{text.noAim}</>
  const noTarget = isTeamsPage ? t.unitGoal.noTarget : text.noTargetOf(teamName)
  return (
    <ul className="ut-aims">
      {aims.map((aim, index) => (
        <li key={`${aim.kpi}-${index}`}>
          <AimOf aim={aim} noTarget={noTarget} />
        </li>
      ))}
    </ul>
  )
}

/** One aim: the KPI by its label, and its target or that the team's unit has none. A KPI neither read lists is named by its id, with no target, which cannot be shown without its unit. */
function AimOf({ aim, noTarget }: { aim: ProjectAim; noTarget: string }) {
  if (aim.known === undefined) return <span className="ut-aim-kpi">{aim.kpi}</span>
  return (
    <>
      <span className="ut-aim-kpi">{aim.known.label}</span>
      {aim.target === undefined ? <span className="muted ut-aim-target">{noTarget}</span> : <TargetLine kpi={aim.known} target={aim.target} />}
    </>
  )
}

/** The target in the words and the forms of the 目標 tab. */
function TargetLine({ kpi, target }: { kpi: Kpi; target: Target }) {
  const { t, fmt } = useI18n()
  const show = useShownTarget(kpi)
  return <span className="ut-aim-target">{t.unitGoal.target(show(target.value), fmt.calendarDate(target.by))}</span>
}
