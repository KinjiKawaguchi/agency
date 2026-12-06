import type { SnapshotSource } from '../api/clientApi'
import { useI18n } from '../i18n'
import { peerText } from './peerText'

/**
 * Warns when a team's data is a copy that could not be refreshed, so the viewer knows how old it is. The reason is the sentence the team's node gave about the failure, drawn as plain text
 * and cut short (`peerText`), since the web has no words of its own for it yet.
 */
export function ReplicaNotice({ source }: { source: SnapshotSource }) {
  const { t, fmt } = useI18n()
  if (source.kind !== 'replica' || source.error === undefined) return null
  const reason = peerText(source.error)
  return (
    <p className="replica-notice" role="status">
      {source.fetchedAt === undefined ? t.app.replica.neverRead(reason) : t.app.replica.staleCopy(fmt.dateTime(source.fetchedAt), reason)}
    </p>
  )
}
