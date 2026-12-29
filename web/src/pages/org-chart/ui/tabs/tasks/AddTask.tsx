import { lazy, Suspense, useMemo } from 'react'
import type { OrgChart } from '@/api/clientApi'
import type { OrgTicketsAnswer } from '@/api/ticketsAnswers'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PlainButton } from '@/shared/ui/plain-button'
import type { UnitTasks } from '../../../model/unitTasks'
import { creatableOf, type Creatable } from './taskModel'
import { useCanCreateTicket } from './useCanCreateTicket'
import '@/i18n/areas/unitTasks'

// The sheet that asks for a new task is loaded when it is first asked for: it carries the signing and the outbox of a decision.
const NewTaskSheet = lazy(() => import('./NewTaskSheet').then((module) => ({ default: module.NewTaskSheet })))

/** Where a new task can be asked for: the places the unit's answered teams gave, when the node lists the capability `createTicket`; none otherwise. */
export function useCreatable(teams: UnitTasks['teams']): readonly Creatable[] {
  const canCreate = useCanCreateTicket()
  return useMemo(() => creatableOf(canCreate ? teams : [], 'merged'), [canCreate, teams])
}

/** The button that asks for a task, alone in the middle of a tab with no task or at the end of the row of views, where a narrow tab leaves its word to a screen reader and the title. It only asks: the sheet is the view's, so that what is typed in it outlives the button. */
export function AddTask({ isAlone = false, onAsk }: { isAlone?: boolean; onAsk: () => void }) {
  const { t } = useI18n()
  return (
    <PlainButton look={isAlone ? 'outline' : 'ghost'} className="ut-add" title={t.unitTasks.newTask.add} aria-haspopup="dialog" onClick={onAsk}>
      <Icon name="add" />
      <span>{t.unitTasks.newTask.add}</span>
    </PlainButton>
  )
}

interface SheetProps {
  chart: OrgChart
  org: OrgTicketsAnswer['org']
  creatable: readonly Creatable[]
  onClose: () => void
}

export function AddTaskSheet({ chart, org, creatable, onClose }: SheetProps) {
  const label = (team: string): string => chart.units.find((one) => one.id === team)?.label ?? team
  return (
    <Suspense fallback={null}>
      <NewTaskSheet creatable={creatable} org={org} teamName={label} onClose={onClose} />
    </Suspense>
  )
}
