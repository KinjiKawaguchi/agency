import { Link } from '@tanstack/react-router'
import { shortTitle, StateIcon, type Held } from '@/entities/task/@x/participant'
import { useI18n } from '@/i18n'
import '@/i18n/areas/whoCard'
import '@/i18n/areas/unitTasks'

interface TasksProps {
  org: string
  member: string
  held: Held
  /** The teams whose tasks are not known. */
  unread: readonly string[]
  onLeave: () => void
}

/** The tasks they hold: at work, waiting for release and next, by project. Nothing where there is none, unless a team could not be read. */
export function Tasks({ org, member, held, unread, onLeave }: TasksProps) {
  const { t, fmt } = useI18n()
  const count = held.groups.reduce((sum, { tasks }) => sum + tasks.length, 0)
  if (count === 0 && unread.length === 0) return null
  return (
    <section>
      <h3>
        {t.whoCard.tasks}
        {/* With a team unread the number would count only the others and read as the whole. */}
        {unread.length === 0 ? <span className="who-card-count">{fmt.integer(count)}</span> : null}
      </h3>
      {held.groups.map(({ project, tasks }) => (
        <div key={project === undefined ? 'no-project' : project.key} className="who-card-project">
          {held.groups.length === 1 && project === undefined ? null : <h4>{project === undefined ? t.whoCard.noProject : project.title}</h4>}
          <ul>
            {tasks.map(({ key, team, ticket }) => (
              <li key={key}>
                <StateIcon state={ticket.status} />
                <Link to="/org/{-$org}/{-$unit}" params={{ org, unit: team }} search={{ tab: 'tasks', task: key, heldBy: member }} onClick={onLeave}>
                  {shortTitle(ticket.title)}
                </Link>
              </li>
            ))}
          </ul>
        </div>
      ))}
      {unread.length === 0 ? null : <p>{t.whoCard.unread(unread)}</p>}
    </section>
  )
}
