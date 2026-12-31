import type { ShownStatus } from '@/api/ticketsAnswers'
import { useI18n } from '@/i18n'
import { Checkbox } from '@/shared/ui/checkbox'
import { ToggleGroup, ToggleGroupItem } from '@/shared/ui/toggle-group'
import { StateIcon } from '@/entities/task'
import { TASK_VIEWS, type TaskView } from './taskModel'
import { TaskViewWord } from './TaskViewWord'
import type { ViewChoices } from './periodModel'
import type { StateChoice } from './treeModel'
import '@/shared/ui/theme.css'
import '@/i18n/areas/unitTasks'

/** How the tab shows its tasks: one row of views, one of them on. */
export function ViewSwitch({ view, onView, choices }: { view: TaskView; onView: (view: TaskView) => void; choices?: ViewChoices }) {
  const { t } = useI18n()
  return (
    <ToggleGroup
      className="ut-views"
      aria-label={t.unitTasks.view.label}
      value={[view]}
      onValueChange={([next]) => {
        // A press on the one that is on would leave none: it stays on.
        if (next !== undefined) onView(next as TaskView)
      }}
    >
      {(choices?.views ?? TASK_VIEWS).map((one) => (
        // On a narrow screen the row scrolls, and the one at its edge is cut: chosen, it comes in whole.
        <ToggleGroupItem key={one} value={one} onClick={(event) => event.currentTarget.scrollIntoView?.({ block: 'nearest', inline: 'nearest' })}>
          <TaskViewWord view={one} tracker={choices?.tracker} />
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  )
}

interface StateProps {
  states: readonly ShownStatus[]
  chosen: StateChoice
  onChoose: (chosen: StateChoice) => void
}

/** The states the tree is narrowed to: all of them, or one that some task is in. A press on the one that is on leaves it on. */
export function StateChoices({ states, chosen, onChoose }: StateProps) {
  const { t } = useI18n()
  return (
    <ToggleGroup
      className="ut-states"
      aria-label={t.unitTasks.detail.state}
      variant="outline"
      size="sm"
      value={[chosen]}
      onValueChange={([next]) => {
        if (next !== undefined) onChoose(next as StateChoice)
      }}
    >
      <ToggleGroupItem value="all">{t.unitTasks.allStates}</ToggleGroupItem>
      {states.map((state) => (
        <ToggleGroupItem key={state} value={state}>
          <StateIcon state={state} decorative />
          {t.unitTasks.states[state]}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  )
}

/** Whether the board has the column of the finished tasks too. */
export function ShowDone({ showDone, onShowDone }: { showDone: boolean; onShowDone: (showDone: boolean) => void }) {
  const { t } = useI18n()
  return (
    <label className="ut-check">
      <Checkbox checked={showDone} onChange={(event) => onShowDone(event.target.checked)} />
      <span>{t.unitTasks.showDone}</span>
    </label>
  )
}
