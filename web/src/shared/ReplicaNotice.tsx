import type { SnapshotSource } from '../api/clientApi'
import { useI18n } from '../i18n'
import { peerText } from './peerText'
import { knownReasonCode } from './reasonCode'

/** Whether a copy of a team's data says why it could not be refreshed: the only copy that ReplicaNotice draws. */
export const hasReplicaNotice = (source: SnapshotSource): source is Extract<SnapshotSource, { kind: 'replica' }> =>
  source.kind === 'replica' && (source.error !== undefined || source.errorCode !== undefined)

/**
 * Warns when a team's data is a copy that could not be refreshed, so the viewer knows how old it is. When the node gave a code for the failure, the cause is said in the web's own words
 * for it and the node's text is not drawn. Without a code, or with one this client does not know, the cause is the sentence the team's node gave, as plain text cut short (`peerText`).
 */
export function ReplicaNotice({ source }: { source: SnapshotSource }) {
  const { t, fmt } = useI18n()
  if (!hasReplicaNotice(source)) return null
  const words = t.app.replica
  const code = knownReasonCode(source.errorCode)
  const when = source.fetchedAt === undefined ? undefined : fmt.dateTime(source.fetchedAt)
  const cause = code === undefined ? undefined : t.app.reasonCodes[code]
  const text = cause === undefined && source.error !== undefined ? peerText(source.error) : undefined
  const shown =
    text !== undefined
      ? when === undefined ? words.neverRead(text) : words.staleCopy(when, text)
      : when === undefined ? words.neverReadFor(cause ?? t.app.reasonCodes.unknown) : words.staleCopyFor(when, cause ?? t.app.reasonCodes.unknown)
  return (
    <p className="replica-notice" role="status">
      {shown}
    </p>
  )
}
