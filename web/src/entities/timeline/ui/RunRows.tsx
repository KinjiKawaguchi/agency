// The background runs of no step, as rows in the shape of a step: those under way each by itself, those that are over under one row.
import { useI18n } from '@/i18n'
import '@/i18n/areas/timeline'
import type { RunRow as Shown, RunTimes } from '../model/shownPlan'
import { RowHead, useLasted, useOpen } from './PlanRows'
import { EndedMark, StepMark } from './TimelineIcons'

function Times({ run }: { run: RunTimes }) {
  const { t, fmt } = useI18n()
  const begun = fmt.clock(run.begunAt)
  return <span className="tl-note">{run.endedAt === undefined ? t.timeline.since(begun) : t.timeline.between(begun, fmt.clock(run.endedAt))}</span>
}

/** What a run is for, how often it ran, and how long the newest took; opened, when each of them ran. */
function RunRow({ row, kind }: { row: Shown; kind: 'doing' | 'ended' }) {
  const { t } = useI18n()
  const text = t.timeline
  const lasted = useLasted()
  const [isOpen, toggle] = useOpen(kind, false)
  return (
    <li data-kind={kind} data-open={isOpen} data-branches="false">
      <RowHead isOpen={isOpen} onToggle={toggle}>
        {kind === 'doing' ? <StepMark kind="doing" label={text.states.doing} /> : <EndedMark label={text.ended} />}
        <span className="tl-words">
          <span className={row.title === undefined ? 'tl-title tl-withheld' : 'tl-title'}>
            {row.title ?? text.untitledRun}
            {row.runs.length === 1 ? null : <> <span className="tl-often">{text.often(row.runs.length)}</span></>}
          </span>
          {isOpen ? row.runs.map((run) => <Times key={run.id} run={run} />) : null}
        </span>
        <span className="tl-took">{lasted(row.ms)}</span>
      </RowHead>
    </li>
  )
}

export function RunRows({ rows, kind }: { rows: readonly Shown[]; kind: 'doing' | 'ended' }) {
  return (
    <ul>
      {rows.map((row) => (
        <RunRow key={row.id} row={row} kind={kind} />
      ))}
    </ul>
  )
}

/** The runs that are over, under one row with how many of them the answer has. Its mark is not that of a done step: a run that failed is over too. */
export function EndedRuns({ rows }: { rows: readonly Shown[] }) {
  const { t } = useI18n()
  const text = t.timeline
  const [isOpen, toggle] = useOpen('ended', false)
  return (
    <ul>
      <li data-kind="ended" data-open={isOpen} data-branches="true">
        <RowHead isOpen={isOpen} onToggle={toggle}>
          <EndedMark label={text.ended} />
          <span className="tl-words">
            <span className="tl-title">{text.endedRuns(rows.reduce((sum, row) => sum + row.runs.length, 0))}</span>
          </span>
        </RowHead>
        <div className="tl-branch">
          <RunRows rows={rows} kind="ended" />
        </div>
      </li>
    </ul>
  )
}
