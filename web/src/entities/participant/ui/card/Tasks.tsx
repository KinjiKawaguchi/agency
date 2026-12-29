import { Lineage, ownIn, type LineageNode } from '@/entities/task/@x/participant'
import { useI18n } from '@/i18n'
import '@/i18n/areas/whoCard'

interface TasksProps {
  tasks: readonly LineageNode[]
  /** The teams whose tasks are not known. */
  unread: readonly string[]
}

/** The tasks they have on hand, each under what it is a part of. Nothing where there is none, unless a team could not be read. */
export function Tasks({ tasks, unread }: TasksProps) {
  const { t, fmt } = useI18n()
  if (tasks.length === 0 && unread.length === 0) return null
  return (
    <section>
      <h3>
        {t.whoCard.tasks}
        {/* With a team unread the number would count only the others and read as the whole. */}
        {unread.length === 0 ? <span className="who-card-count">{fmt.integer(ownIn(tasks))}</span> : null}
      </h3>
      {tasks.length === 0 ? null : <Lineage nodes={tasks} />}
      {unread.length === 0 ? null : <p>{t.whoCard.unread(unread)}</p>}
    </section>
  )
}
