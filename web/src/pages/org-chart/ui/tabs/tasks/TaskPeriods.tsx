import { useI18n } from '@/i18n'
import { ProgressRing } from '@/shared/ui/progress-ring'
import { AlertMark } from '@/shared/ui/alert-mark'
import type { Tracker } from '@/api/ticketsAnswers'
import type { Project, Task } from '@/entities/task'
import { TaskTree } from './TaskTree'
import { ViewIcon } from './TaskViewWord'
import { periodName, type Period, type PeriodGroup, type PeriodView } from './periodModel'
import { rootsOf } from './treeModel'
import '@/i18n/areas/unitTasks'
import './periods.css'

interface PeriodProps {
  periods: readonly PeriodGroup[]
  view: PeriodView
  tracker: Tracker | undefined
  projects: readonly Project[]
  tasks: readonly Task[]
  all: readonly Task[]
  selected: string | undefined
  onOpenTask: (key: string) => void
  onOpenProject: (key: string) => void
}

export function TaskPeriods({ periods, view, tracker, projects, tasks, all, ...tree }: PeriodProps) {
  const { t } = useI18n()
  const matching = new Set(tasks.map(({ key }) => key))
  const none = t.unitTasks.period.none[periodName(view, tracker)]
  return (
    <div className="ut-periods">
      {periods.map(({ period, tasks: members }) => {
        const own = members.filter(({ key }) => matching.has(key))
        return own.length === 0 ? null : (
          <section key={period === undefined ? 'none' : 'id-' + period.id} aria-label={period?.title ?? none}>
            <h3>
              {period === undefined ? <span className="muted">{none}</span> : <PeriodHead period={period} view={view} />}
            </h3>
            <TaskTree roots={rootsOf(projects, own, all)} {...tree} />
          </section>
        )
      })}
    </div>
  )
}

function PeriodHead({ period, view }: { period: Period; view: PeriodView }) {
  const { t, fmt } = useI18n()
  const count = period.tasks
  return (
    <>
      <ViewIcon view={view} />
      <b>{period.title}</b>
      <When period={period} />
      {count === undefined ? null : (
        <span className="ut-period-progress">
          <ProgressRing done={count.done} total={count.total} label={t.unitTasks.progress(fmt.integer(count.done), fmt.integer(count.total))} />
        </span>
      )}
    </>
  )
}

const dayNumber = (day: string) => Date.parse(day) / 86_400_000

function When({ period }: { period: Period }) {
  const { t, locale, fmt } = useI18n()
  const end = 'end' in period ? period.end : period.due
  if (end === undefined) return null
  const now = new Date()
  const today = Date.UTC(now.getFullYear(), now.getMonth(), now.getDate()) / 86_400_000
  const left = dayNumber(end) - today
  const words = t.unitTasks.period
  if (left < 0 && period.tasks !== undefined && period.tasks.done < period.tasks.total) {
    return <span className="ut-period-over"><AlertMark />{words.overdue(fmt.integer(-left))}</span>
  }
  const day = (value: string) => {
    const date = new Date(value)
    const year = date.getUTCFullYear() === now.getFullYear() ? undefined : 'numeric'
    return date.toLocaleDateString(locale, { year, month: 'short', day: 'numeric', timeZone: 'UTC' })
  }
  return (
    <span className="ut-period-when">
      {'start' in period ? words.range(day(period.start), day(end)) : words.by(day(end))}
      {'start' in period && dayNumber(period.start) <= today && left >= 0 ? <b>{words.left(fmt.integer(left))}</b> : null}
    </span>
  )
}
