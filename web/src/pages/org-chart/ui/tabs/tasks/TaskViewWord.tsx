import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import type { TaskView } from './taskModel'
import type { Tracker } from '@/api/ticketsAnswers'
import { periodName } from './periodModel'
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
  milestones: (
    <Drawing>
      <path d="M6 4.5h11.5l-2.5 4 2.5 4H6" fill="currentColor" fillOpacity="0.18" />
      <path d="M6 3.5v17" />
    </Drawing>
  ),
  iterations: (
    <Drawing>
      <path d="M19 10.5a7.3 7.3 0 0 0-13.3-2.2M5 13.5a7.3 7.3 0 0 0 13.3 2.2" />
      <path d="M5.2 4.5v4h4M18.8 19.5v-4h-4" />
    </Drawing>
  ),
  list: <Icon name="tasks" />,
}

export const ViewIcon = ({ view }: { view: TaskView }) => ICONS[view]

/** What a view of the tasks is called in the row of views, with its icon. */
export function TaskViewWord({ view, tracker }: { view: TaskView; tracker: Tracker | undefined }) {
  const { t } = useI18n()
  const word = view === 'milestones' || view === 'iterations' ? t.unitTasks.period.names[periodName(view, tracker)] : t.unitTasks.view[view]
  return (
    <>
      {ICONS[view]}
      {word}
    </>
  )
}
