import type { Activity } from '../activityApi'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export interface ActivityCalls {
  /** What happened in a team after `since` (an RFC 3339 time): board events and messages between its agents, oldest first. */
  activity: (org: string, team: string, since: string, signal?: AbortSignal) => Promise<Activity>
}

// The readers of a screen that loads on demand are fetched with it, not with the script every page loads: nothing reads an answer before the screen is asked for.
export const activityCalls = ({ get }: Transport): ActivityCalls => ({
  activity: async (org, team, since, signal) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/teams/{team}/activity', { org, team }, { since }), signal)
    return checked((await import('../activityAnswers')).readActivity)(raw)
  },
})
