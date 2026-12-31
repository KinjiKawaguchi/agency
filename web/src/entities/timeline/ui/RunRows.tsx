// The background runs of no step, as rows in the shape of a step: those under way each by itself, those that are over under one row.
import { useI18n } from '@/i18n'
import '@/i18n/areas/timeline'
import type { RunRow as Shown, RunTimes } from '../model/shownPlan'
import { RowHead, useLasted, useOpen } from './PlanRows'
import { RunMark } from './TimelineIcons'

function Times({ run }: { run: RunTimes }) {
  const { t, fmt } = useI18n()
  const begun = fmt.clock(run.begunAt)
  return <span className="tl-note">{run.endedAt === undefined ? t.timeline.since(begun) : t.timeline.between(begun, fmt.clock(run.endedAt))}</span>
}

/** What a run is for, how often it ran, whether it failed or was stopped, and how long the newest took; opened, when each of them ran. */
function RunRow({ row }: { row: Shown }) {
  const { t } = useI18n()
  const text = t.timeline
  const lasted = useLasted()
  const { kind } = row
  const [isOpen, toggle] = useOpen(kind, false)
  return (
    <li data-kind={kind} data-open={isOpen} data-branches="false">
      <RowHead isOpen={isOpen} onToggle={toggle}>
        <RunMark kind={kind} label={text.runStates[kind]} />
        <span className="tl-words">
          <span className={row.title === undefined ? 'tl-title tl-withheld' : 'tl-title'}>
            {row.title ?? text.untitledRun}
            {row.runs.length === 1 ? null : <><span className="tl-gap"> </span><span className="tl-often">{text.often(row.runs.length)}</span></>}
          </span>
          {isOpen ? row.runs.map((run) => <Times key={run.id} run={run} />) : null}
        </span>
        {/* The mark says it to who listens. */}
        {kind === 'failed' || kind === 'stopped' ? <span className={`tl-outcome tl-outcome-${kind}`} aria-hidden="true">{text.runStates[kind]}</span> : null}
        <span className="tl-took">{lasted(row.ms)}</span>
      </RowHead>
    </li>
  )
}

export function RunRows({ rows }: { rows: readonly Shown[] }) {
  return (
    <ul>
      {rows.map((row) => (
        <RunRow key={row.id} row={row} />
      ))}
    </ul>
  )
}

const countOf = (rows: readonly Shown[]): number => rows.reduce((sum, row) => sum + row.runs.length, 0)

/** The runs that are over, under one row with how many of them the answer has and how many of those failed. Its mark is not that of a done step: a run that failed is over too. */
export function EndedRuns({ rows }: { rows: readonly Shown[] }) {
  const { t } = useI18n()
  const text = t.timeline
  const failed = countOf(rows.filter((row) => row.kind === 'failed'))
  const [isOpen, toggle] = useOpen('ended', false)
  return (
    <ul>
      <li data-kind="ended" data-open={isOpen} data-branches="true">
        <RowHead isOpen={isOpen} onToggle={toggle}>
          <RunMark kind="ended" label={text.runStates.ended} />
          <span className="tl-words">
            <span className="tl-title">
              {text.endedRuns(countOf(rows))}
              {failed === 0 ? null : <span className="tl-outcome-failed">{text.failedRuns(failed)}</span>}
            </span>
          </span>
        </RowHead>
        <div className="tl-branch">
          <RunRows rows={rows} />
        </div>
      </li>
    </ul>
  )
}
