import type { Timelines } from '../../../../bindings/Timelines'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export type { AgentTimeline } from '../../../../bindings/AgentTimeline'
export type { BackgroundRun } from '../../../../bindings/BackgroundRun'
export type { RunOutcome } from '../../../../bindings/RunOutcome'
export type { Step } from '../../../../bindings/Step'
export type { StepRequest } from '../../../../bindings/StepRequest'
export type { StepSpan } from '../../../../bindings/StepSpan'
export type { StepState } from '../../../../bindings/StepState'
export type { Timelines } from '../../../../bindings/Timelines'

export interface TimelinesCalls {
  /** What each agent of a team plans, does and did in the last day, as the team's node keeps it. */
  timelines: (org: string, team: string, signal?: AbortSignal) => Promise<Timelines>
}

// The readers of a screen that loads on demand are fetched with it, not with the script every page loads: nothing reads an answer before the screen is asked for.
export const timelinesCalls = ({ get }: Transport): TimelinesCalls => ({
  timelines: async (org, team, signal) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/teams/{team}/timelines', { org, team }), signal)
    return checked((await import('../timelineAnswers')).readTimelines)(raw)
  },
})
