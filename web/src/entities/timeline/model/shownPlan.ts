// What an agent's timeline says on a screen: the plan as rows, with the times worked out against the time of the answer
// (the node's clock, never this device's). Words are not chosen here (see PlanRows).
import type { AgentTimeline, BackgroundRun, Step } from '@/api/calls/timelines'

export type ShownKind = 'todo' | 'doing' | 'waiting' | 'blocked' | 'unchanged' | 'paused' | 'done' | 'dropped'

export interface ShownRun {
  id: string
  /** Left out when it was withheld. */
  text?: string
  isRunning: boolean
  /** How long it ran, or has run. */
  ms: number
}

export interface ShownStep {
  id: string
  kind: ShownKind
  /** Undefined when it was withheld. */
  title: string | undefined
  line: string | undefined
  /** When it began and, once over, when it ended. Undefined for a step that has not begun. */
  begunAt: string | undefined
  endedAt: string | undefined
  /** How long it took or has taken; a step made of steps has one only once it is over. */
  ms: number | undefined
  /** How long it has waited, been paused or not changed. */
  heldMs: number | undefined
  runs: readonly ShownRun[]
  /** The open requests of the agent that this step was under way for. */
  requests: readonly string[]
  steps: readonly Row[]
}

/** Steps done long ago, under one row. */
export interface Fold {
  kind: 'fold'
  id: string
  steps: readonly ShownStep[]
}

export type Row = ShownStep | Fold

export interface Progress {
  done: number
  total: number
}

export interface ShownPlan {
  rows: readonly Row[]
  progress: Progress
  /** Runs that belong to no step on this screen. */
  runs: readonly ShownRun[]
}

interface Context {
  now: number
  runs: ReadonlyMap<string, readonly ShownRun[]>
  requests: ReadonlyMap<string, readonly string[]>
}

const FOLD_FROM = 4

const elapsed = (from: string, to: number): number => Math.max(0, to - Date.parse(from))

function kindOf(step: Step): ShownKind {
  return step.state === 'doing' && step.isUnchanged ? 'unchanged' : step.state
}

const isOver = (kind: ShownKind): boolean => kind === 'done' || kind === 'dropped'

/** A step given up before it began is no part of what was done, and is no longer part of the plan. */
const isShown = (step: Step): boolean => step.state !== 'dropped' || step.spans.length > 0

function heldSince(step: Step, kind: ShownKind): string | undefined {
  if (step.steps.length > 0) return undefined
  if (kind === 'paused' || kind === 'unchanged') return step.changedAt
  if (kind !== 'waiting') return undefined
  const open = step.spans.findLast((span) => span.state === 'waiting' && span.to === undefined) // shown-ok(period): a span with no end is still going
  return open === undefined ? step.changedAt : open.from // shown-ok(period): when the wait began
}

function shownStep(step: Step, context: Context): ShownStep {
  const kind = kindOf(step)
  const begunAt = step.spans[0]?.from // shown-ok(period): when the first time of the step began
  const endedAt = begunAt !== undefined && isOver(kind) ? (step.spans.at(-1)?.to ?? step.changedAt) : undefined // shown-ok(period): when its last time ended
  const isTimed = begunAt !== undefined && (step.steps.length === 0 || isOver(kind))
  const held = heldSince(step, kind)
  return {
    id: step.id,
    kind,
    title: step.title,
    line: step.steps.length > 0 ? undefined : step.line,
    begunAt,
    endedAt,
    ms: isTimed ? elapsed(begunAt, endedAt === undefined ? context.now : Date.parse(endedAt)) : undefined,
    heldMs: held === undefined ? undefined : elapsed(held, context.now),
    runs: context.runs.get(step.id) ?? [], // stand-in-ok(optional): the answer has no run of this step
    requests: context.requests.get(step.id) ?? [], // stand-in-ok(optional): the answer has no open request of this step
    steps: rowsOf(step.steps, context),
  }
}

/** Four or more done steps at the head of a list leave the last of them in sight and the others under one row. */
function folded(steps: readonly ShownStep[]): readonly Row[] {
  const firstOpen = steps.findIndex((step) => step.kind !== 'done')
  const done = firstOpen === -1 ? steps.length : firstOpen
  if (done < FOLD_FROM) return steps
  const hidden = steps.slice(0, done - 1)
  return [{ kind: 'fold', id: `fold:${(hidden[0] as ShownStep).id}`, steps: hidden }, ...steps.slice(done - 1)]
}

function rowsOf(steps: readonly Step[], context: Context): readonly Row[] {
  return folded(steps.filter(isShown).map((step) => shownStep(step, context)))
}

/** How many of these steps are done, of those not given up. */
export function progressOf(rows: readonly Row[]): Progress {
  const steps = rows.flatMap((row) => (row.kind === 'fold' ? row.steps : [row])).filter((step) => step.kind !== 'dropped')
  return { done: steps.filter((step) => step.kind === 'done').length, total: steps.length }
}

function shownRun(run: BackgroundRun, now: number): ShownRun {
  const endedAt = run.to // shown-ok(period): absent while it runs
  const ms = elapsed(run.from, endedAt === undefined ? now : Date.parse(endedAt)) // shown-ok(period): from when the run began
  return { id: run.id, ...(run.text === undefined ? {} : { text: run.text }), isRunning: endedAt === undefined, ms }
}

const idsOf = (steps: readonly Step[]): readonly string[] => steps.filter(isShown).flatMap((step) => [step.id, ...idsOf(step.steps)])

function grouped<T>(entries: readonly (readonly [string, T])[]): ReadonlyMap<string, readonly T[]> {
  return entries.reduce((groups, [key, value]) => groups.set(key, [...(groups.get(key) ?? []), value]), new Map<string, T[]>()) // stand-in-ok(index): the groups being built
}

/** The plan of an agent as the answer of `generatedAt` has it. */
export function shownPlan(agent: AgentTimeline, generatedAt: string): ShownPlan {
  const now = Date.parse(generatedAt)
  const ids = new Set(idsOf(agent.steps))
  const isOfAStep = (run: BackgroundRun): boolean => run.step !== undefined && ids.has(run.step)
  const context: Context = {
    now,
    runs: grouped(agent.runs.filter(isOfAStep).map((run) => [run.step as string, shownRun(run, now)] as const)),
    requests: grouped(agent.requests.map((request) => [request.step, request.id] as const)),
  }
  const rows = rowsOf(agent.steps, context)
  return { rows, progress: progressOf(rows), runs: agent.runs.filter((run) => !isOfAStep(run)).map((run) => shownRun(run, now)) }
}
