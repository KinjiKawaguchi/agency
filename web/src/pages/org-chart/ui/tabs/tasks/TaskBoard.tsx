import { useI18n } from '@/i18n'
import { BlockedMark } from './BlockedMark'
import { PlainButton } from '@/shared/ui/plain-button'
import { PriorityIcon, StateIcon, type Task } from '@/entities/task'
import { BOARD_MOST, columnsOf, type StateGroup } from './taskModel'
import '@/i18n/areas/unitTasks'

interface BoardProps {
  tasks: readonly Task[]
  /** Whether the column of the finished tasks is there too. */
  showDone: boolean
  /** The name of an org team as the unit shows it, when tasks come from more than one team (a third line of an item is drawn only then). */
  teamName: ((teams: readonly string[]) => string) | undefined
  selected: string | undefined
  onOpen: (key: string) => void
}

/**
 * The tasks by state, side by side, the highest priority first: a column for each state from what is being worked on to what waits, its head (the state and how many)
 * stuck to the top, at most `BOARD_MOST` items in a column and the rest counted. Each item is a card; the columns stand apart by space alone. On a phone the
 * columns keep their width and the board scrolls sideways.
 */
export function TaskBoard({ tasks, showDone, teamName, selected, onOpen }: BoardProps) {
  const { t } = useI18n()
  const columns = columnsOf(tasks, showDone)
  return (
    <div className="ut-board" role="group" aria-label={t.unitTasks.board.label} style={{ gridTemplateColumns: `repeat(${columns.length}, minmax(220px, 1fr))` }}>
      {columns.map((column) => (
        <Column key={column.state} column={column} teamName={teamName} selected={selected} onOpen={onOpen} />
      ))}
    </div>
  )
}

function Column({ column, teamName, selected, onOpen }: { column: StateGroup } & Pick<BoardProps, 'teamName' | 'selected' | 'onOpen'>) {
  const { t, fmt } = useI18n()
  const word = t.unitTasks.states[column.state]
  const shown = column.tasks.slice(0, BOARD_MOST)
  const rest = column.tasks.length - shown.length
  return (
    <section className="ut-column" aria-label={t.unitTasks.list(word)}>
      <h3 className="ut-column-head">
        <StateIcon state={column.state} decorative />
        <span>{t.unitTasks.group.fold(word, fmt.integer(column.tasks.length))}</span>
      </h3>
      <ul className="ut-cards">
        {shown.map((task) => (
          <li key={task.key}>
            <PlainButton look="bare" className="ut-card" disabled={task.isProvisional === true} aria-current={selected === task.key ? 'true' : undefined} onClick={() => onOpen(task.key)}>
              <span className="ut-card-top">
                <PriorityIcon priority={task.ticket.effectivePriority} />
                <span className="ut-ref">{task.ticket.ref}</span>
                <BlockedMark ticket={task.ticket} />
                <span className="ut-tag">{task.ticket.assignee ?? t.unitTasks.row.unassigned}</span>
              </span>
              <span className="ut-card-title">{task.ticket.title}</span>
              {teamName === undefined ? null : <span className="ut-card-team">{teamName(task.teams)}</span>}
            </PlainButton>
          </li>
        ))}
      </ul>
      {rest > 0 ? <p className="muted ut-card-more">{t.unitTasks.board.more(fmt.integer(rest))}</p> : null}
    </section>
  )
}
