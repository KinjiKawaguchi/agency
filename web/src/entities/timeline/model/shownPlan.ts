// What an agent's timeline says on a screen: the plan as rows, with the times worked out against the time of the answer
// (the node's clock, never this device's). Words are not chosen here (see PlanRows).
import type { AgentTimeline, BackgroundRun, Step } from '@/api/calls/timelines'

export type ShownKind = 'todo' | 'doing' | 'waiting' | 'blocked' | 'unchanged' | 'paused' | 'done' | 'dropped'

/** Where a background run stands. One that went well is `ended`, as one is of which the node was not told how it ended: a command can end without a failure though what it was run for did not go well. */
export type RunKind = 'doing' | 'ended' | 'failed' | 'stopped'

export interface ShownRun {
  id: string
  /** Left out when it was withheld. */
  text?: string
  kind: RunKind
  /** How long it ran, or has run. */
  ms: number
}

export interface RunTimes {
  id: string
  begunAt: string
  /** Undefined while it runs. */
  endedAt: string | undefined
}

/** Runs of no step that say the same of what they are for and stand the same, one after another; most often one. */
export interface RunRow {
  id: string
  kind: RunKind
  /** Undefined when the answer gives none. */
  title: string | undefined
  /** How long the newest of them ran, or has run. */
  ms: number
  /** The newest first. */
  runs: readonly [RunTimes, ...RunTimes[]]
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
  /** The runs under way that belong to no step on this screen, the last begun first. */
  underWay: readonly RunRow[]
  /** Those that are over, the last to end first. */
  ended: readonly RunRow[]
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

function runKind({ to, outcome }: BackgroundRun): RunKind {
  if (to === undefined) return 'doing'
  return outcome === 'failed' || outcome === 'stopped' ? outcome : 'ended'
}

function shownRun(run: BackgroundRun, now: number): ShownRun {
  const endedAt = run.to // shown-ok(period): absent while it runs
  const ms = elapsed(run.from, endedAt === undefined ? now : Date.parse(endedAt)) // shown-ok(period): from when the run began
  return { id: run.id, ...(run.text === undefined ? {} : { text: run.text }), kind: runKind(run), ms }
}

/** The newest first, by when a run ended (now, while it goes on) and then by when it began. The node gives them the oldest first, which settles what is left. */
function newestFirst(runs: readonly BackgroundRun[], now: number): readonly BackgroundRun[] {
  const endOf = (run: BackgroundRun): number => (run.to === undefined ? now : Date.parse(run.to)) // shown-ok(period): absent while it runs
  return runs.toReversed().toSorted((a, b) => endOf(b) - endOf(a) || Date.parse(b.from) - Date.parse(a.from)) // shown-ok(period): when each began
}

function runRow(newest: BackgroundRun, now: number): RunRow {
  const { id, text, from, to } = newest // shown-ok(period): when it began, and when it ended
  return { id, kind: runKind(newest), title: text, ms: shownRun(newest, now).ms, runs: [{ id, begunAt: from, endedAt: to }] }
}

/**
 * Runs of the same title that stand the same, one after another, as one row: one that failed is not lost among those that did not. Two that give no title are never one, since nobody can say that they are the same. A row goes by its oldest run, so that
 * it stays the same row when a newer one joins it.
 */
function joined(runs: readonly BackgroundRun[], now: number): readonly RunRow[] {
  return runs.reduce<readonly RunRow[]>((rows, run) => {
    const last = rows.at(-1)
    const row = runRow(run, now)
    if (last === undefined || last.title === undefined || last.title !== row.title || last.kind !== row.kind) return [...rows, row]
    return [...rows.slice(0, -1), { ...last, id: row.id, runs: [...last.runs, ...row.runs] }]
  }, [])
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
  const loose = newestFirst(agent.runs.filter((run) => !isOfAStep(run)), now)
  const isUnderWay = (run: BackgroundRun): boolean => run.to === undefined // shown-ok(period): absent while it runs
  return { rows, progress: progressOf(rows), underWay: joined(loose.filter(isUnderWay), now), ended: joined(loose.filter((run) => !isUnderWay(run)), now) }
}
