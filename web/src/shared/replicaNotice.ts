import type { SnapshotSource } from '../api/clientApi'
import type { Messages } from '../i18n/en'
import { peerText } from './peerText'
import { knownReasonCode } from './reasonCode'
import '../i18n/areas/unreadTeams'

export type ReplicaSource = Extract<SnapshotSource, { kind: 'replica' }>

/** Whether a copy of a team's data says why it could not be refreshed: the only copy that anything is said of. */
export const hasReplicaNotice = (source: SnapshotSource): source is ReplicaSource =>
  source.kind === 'replica' && (source.error !== undefined || source.errorCode !== undefined)

/**
 * Why a copy could not be refreshed. When the node gave a code for the failure, it is said in the web's own words for it and the node's text is not drawn. Without a code, or with one
 * this client does not know, it is the sentence the team's node gave, as plain text cut short (`peerText`).
 */
export function replicaCause(t: Messages, source: ReplicaSource): string {
  const code = knownReasonCode(source.errorCode)
  if (code !== undefined) return t.app.reasonCodes[code]
  return source.error === undefined ? t.app.reasonCodes.unknown : t.unreadTeams.nodeSaid(peerText(source.error))
}
