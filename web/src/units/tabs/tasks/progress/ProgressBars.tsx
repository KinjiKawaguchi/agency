import { useState } from 'react'
import type { ProjectsProgress } from '../../../../../../bindings/ProjectsProgress'
import { formatDuration } from '../../../../trends/formatDuration'
import { useI18n } from '../../../../i18n'
import { Icon } from '../../../../icons/Icon'
import { IconButton } from '../../../../icons/IconButton'
import { PriorityIcon } from '../icons'
import { isInPicked, scaleOf, spansOf, STALLED_HOURS, taskParts, windowSum, type Picked, type ProgressRow } from './progressModel'
import '../../../../i18n/areas/durationUnits'
import '../../../../i18n/areas/projectProgress'

interface BarsProps {
  rows: readonly ProgressRow[]
  answer: ProjectsProgress
  /** The teams of the unit that did more than one answer reads: their oldest windows count less. */
  cut: readonly string[]
  selected: string | undefined
  onSelect: (key: string) => void
}

/** The name of each window, the most recent first: "In the last hour", "1–3 hours ago", ... Only the first window can end at one hour, since the windows rise from above 0. */
function useWindowNames(windowHours: readonly number[]): readonly string[] {
  const { t } = useI18n()
  const words = t.projectProgress.windows
  return spansOf(windowHours).map(([from, to]) => (to === 1 ? words.lastHour : words.between(from, to)))
}

/**
 * Each project of the unit as one bar of its progress items over the windows the node counted, the oldest on the left and the most recent on the right,
 * drawn against the longest bar so that lengths compare. Touching a part of a bar picks its window; touching the ring of a stalled project picks the
 * projects that stalled. A pick fades what is not in it and hides nothing.
 */
export function ProgressBars({ rows, answer, cut, selected, onSelect }: BarsProps) {
  const { t } = useI18n()
  const words = t.projectProgress
  const [picked, setPicked] = useState<Picked | undefined>(undefined)
  const names = useWindowNames(answer.windowHours)
  const scale = scaleOf(rows)
  const reach = answer.windowHours.at(-1) as number
  const pick = (next: Picked): void => setPicked((was) => (JSON.stringify(was) === JSON.stringify(next) ? undefined : next))
  return (
    <section className="pp" aria-label={words.label}>
      <div className="pp-top">
        <PickedLine rows={rows} picked={picked} names={names} />
        <span className="pp-ramp" aria-hidden="true">
          <span>{words.rampFrom(reach)}</span>
          {names.map((_name, index) => (
            <i key={index} className={`pp-shade-${names.length - 1 - index}`} />
          ))}
          <span>{words.rampTo}</span>
        </span>
        {picked === undefined ? null : (
          <IconButton icon="close" label={words.clear} className="pp-clear" onClick={() => setPicked(undefined)} />
        )}
      </div>
      {cut.length === 0 ? null : <p className="pp-note muted">{words.cut}</p>}
      <ul className="pp-rows">
        {rows.map((row) => (
          <BarRow key={row.key} row={row} scale={scale} names={names} reach={reach} picked={picked} isSelected={selected === row.key} onPick={pick} onOpen={() => onSelect(row.key)} />
        ))}
      </ul>
    </section>
  )
}

function PickedLine({ rows, picked, names }: { rows: readonly ProgressRow[]; picked: Picked | undefined; names: readonly string[] }) {
  const { t } = useI18n()
  const words = t.projectProgress
  if (picked === undefined) return <span className="pp-count">{words.projects(rows.length)}</span>
  if (picked.kind === 'stalled') return <strong className="pp-count" role="status">{words.pickedStalled(rows.filter((row) => row.isStalled).length, STALLED_HOURS)}</strong>
  const { items, projects } = windowSum(rows, picked.index)
  return <strong className="pp-count" role="status">{words.picked(names[picked.index] as string, items, projects)}</strong>
}

interface RowProps {
  row: ProgressRow
  scale: number
  names: readonly string[]
  reach: number
  picked: Picked | undefined
  isSelected: boolean
  onPick: (next: Picked) => void
  onOpen: () => void
}

function BarRow({ row, scale, names, reach, picked, isSelected, onPick, onOpen }: RowProps) {
  const { t } = useI18n()
  const words = t.projectProgress
  const isFaded = !isInPicked(row, picked)
  return (
    <li className={isFaded ? 'pp-row pp-faded' : 'pp-row'} aria-current={isSelected ? 'true' : undefined}>
      <span className="pp-name">
        {row.isStalled ? (
          <button type="button" className="pp-ring" aria-label={words.stalled(STALLED_HOURS)} aria-pressed={picked?.kind === 'stalled'} onClick={() => onPick({ kind: 'stalled' })} />
        ) : (
          <span className="pp-ring-space" />
        )}
        <PriorityIcon priority={row.priority} />
        <strong>{row.title}</strong>
        <span className="muted">{row.ref}</span>
      </span>
      {row.counts === undefined ? (
        <span className="pp-unread muted">{words.teamUnread}</span>
      ) : (
        <>
          <span className="pp-bars">
            <Bar row={row} counts={row.counts} scale={scale} names={names} picked={picked} onPick={onPick} />
            <TasksBar row={row} />
          </span>
          <span className="pp-total">{row.total}</span>
          <span className={row.isStalled ? 'pp-since pp-late' : 'pp-since'}>
            {row.sinceSeconds === undefined ? words.noMove(reach) : words.lastMove(formatDuration(row.sinceSeconds, t.durationUnits))}
          </span>
        </>
      )}
      <span className="pp-waiting" aria-label={words.waiting(row.waiting)}>
        <Icon name="clock" />
        <span aria-hidden="true">{row.waiting}</span>
      </span>
      <IconButton icon="open" label={words.open(row.title)} className="pp-open" onClick={onOpen} />
    </li>
  )
}

function Bar({ row, counts, scale, names, picked, onPick }: { row: ProgressRow; counts: readonly number[]; scale: number; names: readonly string[]; picked: Picked | undefined; onPick: (next: Picked) => void }) {
  const { t } = useI18n()
  if (row.total === 0) return <span className="pp-track pp-empty" role="img" aria-label={t.projectProgress.bar(row.title, 0)} />
  // The oldest window on the left, the most recent on the right, each as long as its share of the longest bar.
  const parts = counts.map((items, index) => ({ items, index })).reverse()
  return (
    <span className="pp-track" role="group" aria-label={t.projectProgress.bar(row.title, row.total)}>
      {parts.map(({ items, index }) =>
        items === 0 ? null : (
          <button
            key={index}
            type="button"
            className={`pp-part pp-shade-${index}${picked?.kind === 'window' && picked.index !== index ? ' pp-dim' : ''}`}
            style={{ width: `${(items / scale) * 100}%` }}
            aria-label={t.projectProgress.segment(names[index] as string, items)}
            aria-pressed={picked?.kind === 'window' && picked.index === index}
            onClick={() => onPick({ kind: 'window', index })}
          />
        ),
      )}
    </span>
  )
}

/** The project's tasks as one bar: the outline is all of them, gray the ones done before the last 24 hours, the colour the ones done in them. */
function TasksBar({ row }: { row: ProgressRow }) {
  const { t } = useI18n()
  const words = t.projectProgress
  if (row.doneIn24Hours === undefined || row.tasks.total === 0) return null
  const { before, day, whole } = taskParts(row.tasks, row.doneIn24Hours)
  const share = (tasks: number): string => `${(tasks / whole) * 100}%`
  return (
    <span className="pp-tasks" role="meter" aria-label={words.tasksOf(row.title, row.tasks.done, whole, day)} aria-valuemin={0} aria-valuemax={whole} aria-valuenow={row.tasks.done}>
      <span className="pp-tasks-track" aria-hidden="true">
        <i className="pp-tasks-before" style={{ width: share(before) }} />
        <i className="pp-tasks-day" style={{ width: share(day) }} />
      </span>
      <span className="pp-tasks-text" aria-hidden="true">
        {words.tasksDone(row.tasks.done, whole, day)}
      </span>
    </span>
  )
}
