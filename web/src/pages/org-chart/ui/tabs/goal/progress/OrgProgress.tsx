import { useQueryClient } from '@tanstack/react-query'
import { useMemo, useState } from 'react'
import type { OrgChart } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { ApiError } from '@/api/errors'
import { formatDuration } from '../../../../model/trends/formatDuration'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { useRead } from '@/reading/useRead'
import { knownReasonCode } from '@/shared/reasonCode'
import { Part } from '@/shared/Part'
import { Skeleton } from '@/shared/Skeleton'
import { ToggleGroup, ToggleGroupItem } from '@/shared/ui/toggle-group'
import '@/shared/ui/theme.css'
import { teamsUnder } from '../../../../model/subtree'
import { daysOf, teamRowsOf } from './progressModel'
import type { OrgProgressRead } from './progressAnswers'
import { PROGRESS_DAYS, progressQuery, type ProgressDays } from './progressQuery'
import './progress.css'
import '@/i18n/areas/durationUnits'
import '@/i18n/areas/unitState'

/** The owner's numbers: a node that answers anyone else 403 or 404 has none to show them. */
const isRefused = (cause: unknown): boolean => cause instanceof ApiError && (cause.status === 403 || cause.status === 404)

const holesOf = (answer: OrgProgressRead) => answer.unavailable.map((one) => ({ part: one.team, state: 'unreadable' as const, why: one.reason }))

/**
 * How the org is doing, on the goals tab of the org's top unit: what was merged and what it cost over 7, 14 or 30 days, a bar for each day, and a row for
 * each team. Only the owner's node answers; for anyone else the section is not there. A figure is drawn from the node's answer, and a bar stands where it is not yet.
 */
export function OrgProgress({ org, chart, unit }: { org: string; chart: OrgChart; unit: string }) {
  const { t } = useI18n()
  const [days, setDays] = useState<ProgressDays>(7)
  const reading = useRead(progressQuery(useApi(), org, days), holesOf)
  const queryClient = useQueryClient()
  const readAgain = () => void queryClient.invalidateQueries({ queryKey: ['org-progress', org] })
  const labels = useMemo(() => new Map(teamsUnder(chart, unit).map((team) => [team.team, team.label])), [chart, unit])
  const labelOf = (team: string): string => labels.get(team) ?? team
  if (reading.status === 'unreadable' && reading.failures.some((failure) => isRefused(failure.cause))) return null
  const progress = reading.status === 'complete' ? reading.value : reading.status === 'partial' ? reading.readSoFar : undefined
  const unavailable = reading.status === 'partial' ? reading.missing.flatMap((one) => (one.state === 'unreadable' ? [one.part] : [])) : []
  // The line of a team that could not report: the code's sentence when the node gave a code this client knows, and never the node's own text.
  const failedLine = (team: string): string => {
    const code = knownReasonCode(progress?.unavailable.find((one) => one.team === team)?.code)
    return code === undefined ? t.unitState.progress.teamFailed(labelOf(team)) : t.unitState.progress.teamFailedFor(labelOf(team), t.app.reasonCodes[code])
  }
  return (
    <Part title={t.unitState.progress.title} icon="activity" className="op" end={<Period days={days} onDays={setDays} />}>
      {reading.status === 'unreadable' ? (
        <div className="op-fail" role="status">
          <span>{t.unitState.progress.failed}</span>
          <IconButton icon="refresh" onClick={readAgain} />
        </div>
      ) : (
        <>
          <Figures progress={progress} />
          <Days progress={progress} />
          <Teams progress={progress} labelOf={labelOf} />
          {unavailable.map((team) => (
            <div key={team} className="op-fail" role="status">
              <span>{failedLine(team)}</span>
              <IconButton icon="refresh" onClick={readAgain} />
            </div>
          ))}
        </>
      )}
    </Part>
  )
}

/** How many days the numbers are of. */
function Period({ days, onDays }: { days: ProgressDays; onDays: (days: ProgressDays) => void }) {
  const { t } = useI18n()
  const choose = ([next]: readonly string[]): void => {
    // A press on the one that is on would leave none: it stays on.
    const period = PROGRESS_DAYS.find((one) => String(one) === next)
    if (period !== undefined) onDays(period)
  }
  return (
    <ToggleGroup aria-label={t.unitState.progress.period} variant="outline" size="sm" value={[String(days)]} onValueChange={choose}>
      {PROGRESS_DAYS.map((period) => <ToggleGroupItem key={period} value={String(period)}>{t.unitState.progress.days(period)}</ToggleGroupItem>)}
    </ToggleGroup>
  )
}

/** What the cost figure leaves out: with no cost, that no team reports usage; with the cost of some teams only, how many are not in it (the figure would read as the whole). */
function costNote(progress: OrgProgressRead | undefined, labels: { costNotKnown: string; costLeftOut: (unknown: number, total: number) => string }): string | undefined {
  if (progress === undefined) return undefined
  if (progress.costUsd === undefined) return labels.costNotKnown
  const unknown = progress.byTeam.filter((team) => team.costUsd === undefined).length
  return unknown === 0 ? undefined : labels.costLeftOut(unknown, progress.byTeam.length)
}

function Figures({ progress }: { progress: OrgProgressRead | undefined }) {
  const { t, fmt } = useI18n()
  const labels = t.unitState.progress.figures
  const money = (amount: number) => `$${fmt.integer(Math.round(amount))}`
  const figure = (key: string, label: string, value: React.ReactNode, note?: string) => (
    <div key={key} className="op-figure">
      <b>{progress === undefined ? <Skeleton kind="short" /> : value}</b>
      <span>{label}</span>
      {progress === undefined || note === undefined ? null : <span>{note}</span>}
    </div>
  )
  return (
    <div className="op-figures">
      {figure('merged', labels.merged, progress?.merged)}
      {figure('reverts', labels.reverts, progress?.reverts)}
      {figure('members', labels.members, <>{progress?.membersBusy}<small> / {progress?.members.length}</small></>)}
      {progress !== undefined && progress.utilization === undefined ? null : figure('busy', labels.busy, <>{progress?.utilization === undefined ? null : Math.round(progress.utilization * 100)}<small>%</small></>)}
      {figure('cost', labels.cost, progress?.costUsd === undefined ? '—' : money(progress.costUsd), costNote(progress, labels))}
    </div>
  )
}

function Days({ progress }: { progress: OrgProgressRead | undefined }) {
  const { t, fmt } = useI18n()
  if (progress === undefined) return <div className="op-days"><Skeleton kind="box" /></div>
  const days = daysOf(progress)
  const shows = (index: number) => (days.length <= 14 ? true : (days.length - 1 - index) % 5 === 0)
  return (
    <ol className="op-days" aria-label={t.unitState.progress.perDay} style={{ gridTemplateColumns: `repeat(${days.length}, minmax(0, 1fr))`, columnGap: days.length > 14 ? '2px' : undefined }}>
      {days.map((day, index) => (
        <li key={day.date} aria-label={t.unitState.progress.day(fmt.shortDate(day.date), day.merged)}>
          <span className="op-count" aria-hidden="true">{days.length <= 14 ? day.merged : ''}</span>
          <i aria-hidden="true" style={{ height: `${day.height}%` }} />
          <span className="op-date" aria-hidden="true">{shows(index) ? day.date.slice(5).replace('-', '/') : ''}</span>
        </li>
      ))}
    </ol>
  )
}

function Teams({ progress, labelOf }: { progress: OrgProgressRead | undefined; labelOf: (team: string) => string }) {
  const { t, fmt } = useI18n()
  const text = t.unitState.progress
  if (progress === undefined) return <div className="op-teams"><h4>{text.teams}</h4><Skeleton kind="line" /><Skeleton kind="line" /></div>
  const rows = teamRowsOf(progress)
  if (rows.length === 0) return null
  return (
    <div className="op-teams">
      <h4>{text.teams}</h4>
      {rows.map((row) => (
        <div key={row.team} className="op-team">
          <strong className="op-name">{labelOf(row.team)}</strong>
          <span className="op-track" aria-hidden="true"><i style={{ width: `${row.share}%` }} /></span>
          <span className="op-n" title={text.teamMerged}>{row.merged}</span>
          {row.costUsd === undefined
            ? <span className="op-cost" role="img" aria-label={text.teamCostNotKnown}>—</span>
            : <span className="op-cost">{`$${fmt.integer(Math.round(row.costUsd))}`}</span>}
          {row.waitingSeconds === undefined ? <span /> : (
            <span className="op-wait" title={text.waitedWhy}>
              <Icon name="clock" />
              {text.waited(formatDuration(row.waitingSeconds, t.durationUnits))}
            </span>
          )}
        </div>
      ))}
    </div>
  )
}
