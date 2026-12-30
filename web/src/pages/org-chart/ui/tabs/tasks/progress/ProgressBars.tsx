import { useState, type ReactNode } from 'react'
import type { ReadProjectsProgress } from './projectsProgressAnswers'
import { formatDuration } from '@/trends/formatDuration'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { PlainButton } from '@/shared/ui/plain-button'
import { PriorityIcon } from '@/entities/task'
import { isInPicked, spansOf, STALLED_HOURS, windowSum, type Picked, type ProgressRow } from './progressModel'
import '@/i18n/areas/durationUnits'
import '@/i18n/areas/projectProgress'

interface BarsProps {
  rows: readonly ProgressRow[]
  answer: ReadProjectsProgress
  /** The teams of the unit that did more than one answer reads: their oldest windows count less. */
  cut: readonly string[]
  selected: string | undefined
  onSelect: (key: string) => void
  detail?: boolean
  childrenOf?: ((key: string) => ReactNode) | undefined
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
export function ProgressBars({ rows, answer, cut, selected, onSelect, detail, childrenOf }: BarsProps) {
  const { t } = useI18n()
  const words = t.projectProgress
  const [picked, setPicked] = useState<Picked | undefined>(undefined)
  const names = useWindowNames(answer.windowHours)
  const reach = answer.windowHours.at(-1) as number
  const pick = (next: Picked): void => setPicked((was) => (JSON.stringify(was) === JSON.stringify(next) ? undefined : next))
  return (
    <section className="pp" aria-label={words.label}>
      <div className="pp-top">
        <PickedLine rows={rows} picked={picked} names={names} />
        <span className="pp-ramp" aria-hidden="true">
          <i className="pp-before" />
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
      {detail ? rows.map((row) => row.isRead ? <Bar key={row.key} row={row} names={names} picked={picked} onPick={pick} /> : <span key={row.key} className="pp-unread muted">{words.teamUnread}</span>) : (
        <ul className="pp-rows">
          {rows.map((row) => (
            <BarRow key={row.key} row={row} names={names} reach={reach} picked={picked} isSelected={selected === row.key} onPick={pick} onOpen={() => onSelect(row.key)}>{childrenOf?.(row.key)}</BarRow>
          ))}
        </ul>
      )}
    </section>
  )
}

function PickedLine({ rows, picked, names }: { rows: readonly ProgressRow[]; picked: Picked | undefined; names: readonly string[] }) {
  const { t } = useI18n()
  const words = t.projectProgress
  if (picked === undefined) return <span className="pp-count">{words.projects(rows.length)}</span>
  if (picked.kind === 'stalled') return <strong className="pp-count" role="status">{words.pickedStalled(rows.filter((row) => row.isStalled).length, STALLED_HOURS)}</strong>
  const { tasks, projects } = windowSum(rows, picked.index)
  return <strong className="pp-count" role="status">{words.pickedDone(names[picked.index] as string, tasks, projects)}</strong>
}

interface RowProps {
  row: ProgressRow
  names: readonly string[]
  reach: number
  picked: Picked | undefined
  isSelected: boolean
  onPick: (next: Picked) => void
  onOpen: () => void
  children?: ReactNode
}

function BarRow({ row, names, reach, picked, isSelected, onPick, onOpen, children }: RowProps) {
  const { t } = useI18n()
  const words = t.projectProgress
  const isFaded = !isInPicked(row, picked)
  return (
    <li className={isFaded ? 'pp-row pp-faded' : 'pp-row'} aria-current={isSelected ? 'true' : undefined}>
      <span className="pp-name">
        {row.isStalled ? (
          <PlainButton look="bare" className="pp-ring" aria-label={words.stalled(STALLED_HOURS)} aria-pressed={picked?.kind === 'stalled'} onClick={() => onPick({ kind: 'stalled' })} />
        ) : (
          <span className="pp-ring-space" />
        )}
        <PriorityIcon priority={row.priority} />
        <strong>{row.title}</strong>
        <span className="muted">{row.ref}</span>
      </span>
      {!row.isRead ? (
        <span className="pp-unread muted">{words.teamUnread}</span>
      ) : (
        <>
          <Bar row={row} names={names} picked={picked} onPick={onPick} />
          <span className="pp-total">{words.tasksCaption(row.bar.done, row.bar.whole)}</span>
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
      {children}
    </li>
  )
}

/**
 * The project's tasks as one bar. The dotted frame is all of them; the done ones fill it from the left: gray the ones done before the last 24 hours, then
 * one part for each window the node counted, the oldest first, in the colour of that window. Touching a part of a window picks it. A node that does not
 * count by window gives one part of the done tasks, in no window's colour.
 */
function Bar({ row, names, picked, onPick }: { row: ProgressRow; names: readonly string[]; picked: Picked | undefined; onPick: (next: Picked) => void }) {
  const { t } = useI18n()
  const words = t.projectProgress
  const { bar } = row
  const share = (tasks: number): string => `${bar.whole === 0 ? 0 : (tasks / bar.whole) * 100}%`
  const inDay = bar.byWindow?.reduce((sum, one) => sum + one, 0)
  // The oldest window on the left, the most recent on the right.
  const parts = bar.byWindow === undefined ? [] : bar.byWindow.map((tasks, index) => ({ tasks, index })).reverse()
  return (
    <span className="pp-track" role="group" aria-label={inDay === undefined ? words.doneOf(row.title, bar.done, bar.whole) : words.tasksOf(row.title, bar.done, bar.whole, inDay)}>
      {bar.before === 0 ? null : (
        <i
          className={bar.byWindow === undefined ? 'pp-part pp-unsplit' : 'pp-part pp-before'}
          style={{ width: share(bar.before) }}
          role={bar.byWindow === undefined ? undefined : 'img'}
          aria-label={bar.byWindow === undefined ? undefined : words.doneBefore(bar.before)}
        />
      )}
      {parts.map(({ tasks, index }) =>
        tasks === 0 ? null : (
          <PlainButton
            look="bare"
            key={index}
            className={`pp-part pp-shade-${index}${picked?.kind === 'window' && picked.index !== index ? ' pp-dim' : ''}`}
            style={{ width: share(tasks) }}
            aria-label={words.doneSegment(names[index] as string, tasks)}
            aria-pressed={picked?.kind === 'window' && picked.index === index}
            onClick={() => onPick({ kind: 'window', index })}
          />
        ),
      )}
    </span>
  )
}
