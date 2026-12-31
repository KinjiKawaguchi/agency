// The timelines answer comes from the node, so it is read once, here, before a screen sees it. A plan is never
// drawn in part: an agent with a step, a run or a request that cannot be read is given as unreadable, with none
// of it, so that a shorter plan is never taken for the whole. The other agents of the answer are still read.
import { printable } from '../shared/printable'
import type { AgentTimeline, BackgroundRun, RunOutcome, Step, StepRequest, StepSpan, StepState, Timelines } from './calls/timelines'
import { MalformedAnswer } from './malformedAnswer'

const STATES: ReadonlySet<string> = new Set<StepState>(['todo', 'doing', 'waiting', 'blocked', 'paused', 'done', 'dropped'])
const OUTCOMES: ReadonlySet<unknown> = new Set<RunOutcome>(['succeeded', 'failed', 'stopped'])
/** The node refuses a plan deeper than four: this only keeps the reader from running out of stack. */
const MAX_DEPTH = 16

type Raw = Record<string, unknown>

function objectOf(value: unknown, what: string): Raw {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) throw new MalformedAnswer(what)
  return value as Raw
}

function listOf<T>(value: unknown, what: string, read: (one: unknown) => T): T[] {
  if (!Array.isArray(value)) throw new MalformedAnswer(what)
  return value.map(read)
}

function textOf(value: unknown, what: string): string {
  if (typeof value !== 'string' || value === '') throw new MalformedAnswer(what)
  return value
}

function timeOf(value: unknown, what: string): string {
  const time = textOf(value, what)
  if (Number.isNaN(Date.parse(time))) throw new MalformedAnswer(what)
  return time
}

function flagOf(value: unknown, what: string): boolean {
  if (typeof value !== 'boolean') throw new MalformedAnswer(what)
  return value
}

/** An optional field as a property that is there only when the node gave it. */
function given<K extends string>(key: K, value: unknown, read: (value: unknown, what: string) => string): { [P in K]?: string } {
  return value === undefined ? {} : ({ [key]: read(value, key) } as { [P in K]?: string })
}

const lineOf = (value: unknown, what: string): string => printable(textOf(value, what))

function stateOf(value: unknown): StepState {
  if (typeof value !== 'string' || !STATES.has(value)) throw new MalformedAnswer('step state')
  return value as StepState
}

function spanOf(raw: unknown): StepSpan {
  const span = objectOf(raw, 'span')
  const from = timeOf(span.from, 'span start') // shown-ok(period): when this time of the step began
  return { state: stateOf(span.state), from, ...given('to', span.to, timeOf) } // shown-ok(period): and when it ended
}

function stepOf(raw: unknown, depth: number): Step {
  if (depth > MAX_DEPTH) throw new MalformedAnswer('step depth')
  const step = objectOf(raw, 'step')
  return {
    id: textOf(step.id, 'step id'),
    ...given('title', step.title, textOf),
    ...given('ref', step.ref, lineOf),
    state: stateOf(step.state),
    ...given('line', step.line, lineOf),
    isWithheld: flagOf(step.isWithheld, 'step'),
    changedAt: timeOf(step.changedAt, 'step change time'),
    isUnchanged: flagOf(step.isUnchanged, 'step'),
    spans: listOf(step.spans, 'spans', spanOf),
    steps: listOf(step.steps, 'steps', (one) => stepOf(one, depth + 1)),
  }
}

/** How a run that is over ended. A word this client does not know is read as none, and the run stays. */
function outcomeOf(run: Raw): { outcome?: RunOutcome } {
  return run.to !== undefined && OUTCOMES.has(run.outcome) ? { outcome: run.outcome as RunOutcome } : {} // shown-ok(period): absent while it runs
}

function runOf(raw: unknown): BackgroundRun {
  const run = objectOf(raw, 'run')
  const from = timeOf(run.from, 'run start') // shown-ok(period): when the run began
  return { id: textOf(run.id, 'run id'), ...given('text', run.text, textOf), ...given('step', run.step, textOf), from, ...given('to', run.to, timeOf), ...outcomeOf(run) } // shown-ok(period): and when it ended
}

function requestOf(raw: unknown): StepRequest {
  const request = objectOf(raw, 'request')
  return { id: textOf(request.id, 'request id'), step: textOf(request.step, 'request step') }
}

/** One agent; one whose entry cannot be read is unreadable, which is not the same as an agent with no plan. */
function agentOf(raw: unknown): AgentTimeline {
  const agent = objectOf(raw, 'agent')
  const name = textOf(agent.name, 'agent name')
  const unreadable: AgentTimeline = { name, steps: [], runs: [], requests: [], isUnreadable: true }
  try {
    if (flagOf(agent.isUnreadable, 'agent')) return unreadable
    return {
      name,
      steps: listOf(agent.steps, 'steps', (one) => stepOf(one, 1)),
      runs: listOf(agent.runs, 'runs', runOf),
      requests: listOf(agent.requests, 'requests', requestOf),
      isUnreadable: false,
    }
  } catch (error) {
    if (error instanceof MalformedAnswer) return unreadable
    throw error
  }
}

export function readTimelines(raw: unknown): Timelines {
  const answer = objectOf(raw, 'timelines')
  return {
    org: textOf(answer.org, 'org'),
    team: textOf(answer.team, 'team'),
    generatedAt: timeOf(answer.generatedAt, 'time'),
    since: timeOf(answer.since, 'start time'),
    agents: listOf(answer.agents, 'agents', agentOf),
  }
}
