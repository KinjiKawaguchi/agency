import type { HoldInput } from '../../../../bindings/HoldInput'
import type { SeenInput } from '../../../../bindings/SeenInput'
import { at } from '../routes'
import type { Transport } from './transport'

export interface RequestHoldCalls {
  /** Puts a request off until a time (RFC 3339), or without one: it leaves what waits for the viewer. A held request is held anew. */
  hold: (org: string, team: string, id: string, until: string | undefined) => Promise<void>
  /** Brings it back at once; the same answer when it was not held. */
  takeBack: (org: string, team: string, id: string) => Promise<void>
  /** The viewer has seen the thread of a request they are in talk about up to this time: that of the newest message shown. */
  seen: (org: string, team: string, id: string, upTo: string) => Promise<void>
}

// Asked for with what puts a request off (`api.calls(requestHoldCalls)`), not with the script every page loads.
export const requestHoldCalls = ({ post, remove }: Transport): RequestHoldCalls => ({
  hold: async (org, team, id, until) => {
    await post<unknown>(at('POST /api/orgs/{org}/teams/{team}/requests/{id}/hold', { org, team, id }), (until === undefined ? {} : { until }) satisfies HoldInput)
  },
  takeBack: async (org, team, id) => {
    await remove(at('DELETE /api/orgs/{org}/teams/{team}/requests/{id}/hold', { org, team, id }))
  },
  seen: async (org, team, id, upTo) => {
    await post<unknown>(at('POST /api/orgs/{org}/teams/{team}/requests/{id}/seen', { org, team, id }), { upTo } satisfies SeenInput)
  },
})
