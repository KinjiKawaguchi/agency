import { useId, useRef, useState, type KeyboardEvent } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { Button } from '@/shared/ui/button'
import { Toggle } from '@/shared/ui/toggle'
import { priorityWord } from '@/entities/task'
import { filterCount, NO_FILTERS, PRIORITY_CHOICES, type Filters, type PriorityFilter } from './taskModel'
import '@/i18n/areas/unitTasks'

interface FilterProps {
  filters: Filters
  onChange: (next: Filters) => void
  assignees: readonly string[]
  projects: ReadonlyArray<{ key: string; title: string }>
  /** Only the tasks' list narrows by a project in no project; the projects' list names the project itself. */
  view: 'tasks' | 'projects'
}

interface Choice {
  value: string
  label: string
}

/** A row of toggle chips, one for each choice: pressing the chosen one again takes the filter off, so that "all" is never a chip. */
function ChoiceRow({ name, choices, chosen, onChoose }: { name: string; choices: readonly Choice[]; chosen: string; onChoose: (value: string) => void }) {
  return (
    <div className="ut-fgroup" role="group" aria-label={name}>
      <span className="ut-flabel">{name}</span>
      <div className="ut-fchips">
        {choices.map((choice) => (
          <Toggle key={choice.value} variant="outline" className="ut-fchip" pressed={chosen === choice.value} onPressedChange={(isPressed) => onChoose(isPressed ? choice.value : 'all')}>
            <span>{choice.label}</span>
          </Toggle>
        ))}
      </div>
    </div>
  )
}

/**
 * The filters of the tab, in the inbox's form: one icon button that opens the choices (a row of chips for the priority, the assignee and the project, one choice for each), and the
 * choices made as chips under it, each of which takes itself away. The button says how many of the three narrow the list.
 */
export function TaskFilters({ filters, onChange, assignees, projects, view }: FilterProps) {
  const { t } = useI18n()
  const words = t.unitTasks.filters
  const [isOpen, setIsOpen] = useState(false)
  const bar = useRef<HTMLDivElement>(null)
  const panel = useId()
  const count = filterCount(filters)
  const priorityName = (one: PriorityFilter): string => t.unitTasks.priorities[priorityWord(one === 'none' || one === 'all' ? undefined : one)]
  const titleOf = (key: string): string => projects.find((one) => one.key === key)?.title ?? key
  const chips = [
    ...(filters.priority === 'all' ? [] : [{ id: 'priority', label: t.unitTasks.priorityOf(priorityName(filters.priority)), drop: () => onChange({ ...filters, priority: 'all' }) }]),
    ...(filters.assignee === 'all' ? [] : [{ id: 'assignee', label: filters.assignee === 'none' ? words.unassigned : words.assigneeOf(filters.assignee), drop: () => onChange({ ...filters, assignee: 'all' }) }]),
    ...(filters.project === 'all' ? [] : [{ id: 'project', label: filters.project === 'none' ? words.noProject : words.projectOf(titleOf(filters.project)), drop: () => onChange({ ...filters, project: 'all' }) }]),
  ]
  const close = (event: KeyboardEvent): void => {
    if (event.key !== 'Escape' || !isOpen) return
    event.stopPropagation()
    setIsOpen(false)
    bar.current?.querySelector('button')?.focus()
  }
  return (
    <div className="ut-filters" onKeyDown={close}>
      <div className="ut-fbar" ref={bar}>
        <IconButton icon="filter" label={count === 0 ? undefined : words.withCount(t.icons.words.filter, count)} aria-expanded={isOpen} aria-controls={panel} className={count > 0 ? 'is-on' : undefined} onClick={() => setIsOpen((open) => !open)} />
      </div>
      {isOpen ? (
        <div className="ut-fpanel" id={panel}>
          <ChoiceRow name={words.priority} choices={PRIORITY_CHOICES.map((one) => ({ value: one, label: priorityName(one) }))} chosen={filters.priority} onChoose={(value) => onChange({ ...filters, priority: value as PriorityFilter })} />
          <ChoiceRow name={words.assignee} choices={[{ value: 'none', label: words.unassigned }, ...assignees.map((name) => ({ value: name, label: name }))]} chosen={filters.assignee} onChoose={(value) => onChange({ ...filters, assignee: value })} />
          <ChoiceRow
            name={words.project}
            choices={[...(view === 'projects' ? [] : [{ value: 'none', label: words.noProject }]), ...projects.map((project) => ({ value: project.key, label: project.title }))]}
            chosen={filters.project}
            onChoose={(value) => onChange({ ...filters, project: value })}
          />
        </div>
      ) : null}
      {chips.length === 0 ? null : (
        <div className="ut-fapplied" role="group" aria-label={words.applied}>
          {chips.map((chip) => (
            <Button key={chip.id} variant="secondary" className="ut-achip" aria-label={words.drop(chip.label)} onClick={chip.drop}>
              <span>{chip.label}</span>
              <Icon name="close" />
            </Button>
          ))}
          {chips.length > 1 ? (
            <Button variant="ghost" size="sm" onClick={() => onChange(NO_FILTERS)}>
              {words.clearAll}
            </Button>
          ) : null}
        </div>
      )}
    </div>
  )
}
