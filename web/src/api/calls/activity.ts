import { readActivity } from '../activityAnswers'
import type { Activity } from '../activityApi'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export interface ActivityCalls {
  /** What happened in a team after `since` (an RFC 3339 time): board events and messages between its agents, oldest first. */
  activity: (org: string, team: string, since: string, signal?: AbortSignal) => Promise<Activity>
}

export const activityCalls = ({ get }: Transport): ActivityCalls => ({
  activity: (org, team, since, signal) => get<unknown>(at('GET /api/orgs/{org}/teams/{team}/activity', { org, team }, { since }), signal).then(checked(readActivity)),
})
