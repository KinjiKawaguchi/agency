import type { TeamRequest } from '../../api/teamview'

/** The mark of a request that came with an agent key: raised with one, or with one that was revoked since. */
export type ViaMark = 'agentKey' | 'revokedAgentKey'

/**
 * The mark of a request, from `via` as the team's node gives it (the node sets it from its own record, never from the runtime). A value this
 * screen does not know is marked as `agent-key`, so that a later value needs no new release; a request with no `via` has no mark.
 */
export function viaMarkOf(request: Pick<TeamRequest, 'via'>): ViaMark | undefined {
  if (request.via === undefined) return undefined
  return request.via === 'revoked-agent-key' ? 'revokedAgentKey' : 'agentKey'
}
