// The steps of a plan as one line from top to bottom, with the steps a step is made of branching off it.
import { Link } from '@tanstack/react-router'
import { useState, type ReactNode } from 'react'
import { useRequestLink } from '@/shared/lib/requestLink'
import { RequestLine, type DeskItem } from '@/entities/request-link/@x/timeline'
import { requestKey } from '@/api/teams'
import { useI18n } from '@/i18n'
import '@/i18n/areas/timeline'
import { ProgressRing } from '@/shared/ui/progress-ring'
import type { Fold, Row, ShownKind, ShownRun, ShownStep } from '../model/shownPlan'
import { progressOf } from '../model/shownPlan'
import { Chevron, StepMark } from './TimelineIcons'
import { PlainButton } from '@/shared/ui/plain-button'

export interface PlanTeam {
  org: string
  team: string
  requests?: readonly DeskItem[] | undefined
}

const MINUTE = 60_000

export function useLasted(): (ms: number) => string {
  const { t } = useI18n()
  return (ms) => t.timeline.lasted(Math.floor(ms / MINUTE))
}

function RunLine({ run }: { run: ShownRun }) {
  const { t } = useI18n()
  const lasted = useLasted()
  return <span className={run.kind === 'failed' ? 'tl-note tl-outcome-failed' : 'tl-note'}>{t.timeline.runs[run.kind](run.text, lasted(run.ms))}</span>
}

const isUnderWay = (kind: ShownKind): boolean => kind !== 'todo' && kind !== 'done' && kind !== 'dropped'

/** Whether a row is open: as the member left it, until the row's state changes. */
export function useOpen(state: string, isOpenAtFirst: boolean): [boolean, () => void] {
  const [choice, setChoice] = useState<{ state: string; isOpen: boolean }>()
  const isOpen = choice?.state === state ? choice.isOpen : isOpenAtFirst
  return [isOpen, () => setChoice({ state, isOpen: !isOpen })]
}

interface HeadProps {
  isOpen: boolean
  onToggle: (() => void) | undefined
  children: ReactNode
}

/** The line of a row: a button when there is something to open, and plain text when there is not. */
export function RowHead({ isOpen, onToggle, children }: HeadProps) {
  if (onToggle === undefined) return <div className="tl-head">{children}</div>
  return (
    <PlainButton look="bare" className="tl-head" aria-expanded={isOpen} onClick={onToggle}>
      {children}
      <Chevron />
    </PlainButton>
  )
}

function StepWords({ step, isOpen }: { step: ShownStep; isOpen: boolean }) {
  const { t, fmt } = useI18n()
  const lasted = useLasted()
  const text = t.timeline
  const isLeaf = step.steps.length === 0
  const isOver = step.kind === 'done' || step.kind === 'dropped'
  const held = step.heldMs === undefined ? undefined : lasted(step.heldMs)
  const heldWords = step.kind === 'waiting' ? text.waitingFor : step.kind === 'unchanged' ? text.unchangedFor : text.pausedFor
  const times = !isOpen || !isLeaf || step.begunAt === undefined ? undefined : step.endedAt === undefined ? text.since(fmt.clock(step.begunAt)) : text.between(fmt.clock(step.begunAt), fmt.clock(step.endedAt))
  return (
    <span className="tl-words">
      <span className={step.title === undefined ? 'tl-title tl-withheld' : 'tl-title'}>{step.title ?? text.withheld}</span>
      {step.line !== undefined && (!isOver || isOpen) ? <span className="tl-line">{step.line}</span> : null}
      {held === undefined ? null : <span className="tl-note tl-held">{heldWords(held)}</span>}
      {step.kind === 'dropped' ? <span className="tl-note">{text.droppedNote}</span> : null}
      {step.runs.map((run) => (
        <RunLine key={run.id} run={run} />
      ))}
      {times === undefined ? null : <span className="tl-note">{times}</span>}
    </span>
  )
}

function StepLink({ id, team }: { id: string; team: PlanTeam }) {
  const { t } = useI18n()
  const key = requestKey(team, { id })
  const link = useRequestLink(key)
  const item = team.requests?.find((one) => one.key === key)
  return item === undefined ? <Link className="tl-request" {...link}>{t.timeline.openRequest}</Link> : <RequestLine item={item} />
}

function StepRow({ step, team }: { step: ShownStep; team: PlanTeam }) {
  const { t } = useI18n()
  const lasted = useLasted()
  const hasSteps = step.steps.length > 0
  const [isOpen, toggle] = useOpen(step.kind, hasSteps && isUnderWay(step.kind))
  const progress = progressOf(step.steps)
  return (
    <li data-kind={step.kind} data-open={isOpen} data-branches={hasSteps}>
      <RowHead isOpen={isOpen} onToggle={hasSteps || step.begunAt !== undefined ? toggle : undefined}>
        <StepMark kind={step.kind} label={t.timeline.states[step.kind]} />
        <StepWords step={step} isOpen={isOpen} />
        {progress.total === 0 || step.kind === 'done' ? null : <ProgressRing done={progress.done} total={progress.total} label={t.timeline.progress(progress.done, progress.total)} />}
        {step.ms === undefined ? null : <span className="tl-took">{lasted(step.ms)}</span>}
      </RowHead>
      {step.requests.map((id) => (
        <StepLink key={id} id={id} team={team} />
      ))}
      {hasSteps ? <Branch rows={step.steps} team={team} /> : null}
    </li>
  )
}

function FoldRow({ fold, team }: { fold: Fold; team: PlanTeam }) {
  const { t } = useI18n()
  const [isOpen, toggle] = useOpen('done', false)
  return (
    <li data-kind="done" data-open={isOpen} data-branches="true">
      <RowHead isOpen={isOpen} onToggle={toggle}>
        <StepMark kind="done" label={t.timeline.states.done} />
        <span className="tl-words">
          <span className="tl-title">{t.timeline.fold(fold.steps.length)}</span>
        </span>
      </RowHead>
      <Branch rows={fold.steps} team={team} />
    </li>
  )
}

function Branch({ rows, team }: { rows: readonly Row[]; team: PlanTeam }) {
  return (
    <div className="tl-branch">
      <PlanRows rows={rows} team={team} />
    </div>
  )
}

export function PlanRows({ rows, team }: { rows: readonly Row[]; team: PlanTeam }) {
  return (
    <ul>
      {rows.map((row) => (row.kind === 'fold' ? <FoldRow key={row.id} fold={row} team={team} /> : <StepRow key={row.id} step={row} team={team} />))}
    </ul>
  )
}
