import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import type { TaskView } from './taskModel'
import '@/i18n/areas/unitTasks'

const Drawing = ({ children }: { children: ReactNode }) => (
  <svg className="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    {children}
  </svg>
)

const ICONS: Record<TaskView, ReactNode> = {
  tree: <Icon name="org-chart" />,
  board: (
    <Drawing>
      <rect x="4" y="4.5" width="4.5" height="15" rx="1.5" fill="currentColor" fillOpacity="0.18" />
      <rect x="10" y="4.5" width="4.5" height="10" rx="1.5" />
      <rect x="16" y="4.5" width="4.5" height="6" rx="1.5" />
    </Drawing>
  ),
  projects: (
    <Drawing>
      <path d="m12 3.5 7.5 4.2v8.6L12 20.5l-7.5-4.2V7.7z" fill="currentColor" fillOpacity="0.18" />
      <path d="m4.7 7.8 7.3 4.1 7.3-4.1M12 12v8.3" />
    </Drawing>
  ),
  list: <Icon name="tasks" />,
}

/** What a view of the tasks is called in the row of views, with its icon. */
export function TaskViewWord({ view }: { view: TaskView }) {
  const { t } = useI18n()
  return (
    <>
      {ICONS[view]}
      {t.unitTasks.view[view]}
    </>
  )
}
