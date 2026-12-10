import { useQueryClient } from '@tanstack/react-query'
import { failureText } from '../../../api/failure'
import { TEAM_KEY } from '../../../api/queries'
import { useI18n } from '../../../i18n'
import { hasReplicaNotice, ReplicaNotice } from '../../../shared/ReplicaNotice'
import type { TeamLine } from './participants'
import '../../../i18n/areas/talk'

/**
 * What the state tab says of the teams it could not read as they are: one line above the lanes, in the words of the lists that miss a team. A team that failed is named, and its agents
 * are said not to be listed, with why; a team shown as a copy says how old the copy is and why it was not refreshed. One button reads them all again. A team being read has no line:
 * its place in the lanes is a skeleton, and a team read from its own node has nothing to say.
 */
export function TeamNotices({ lines }: { lines: readonly TeamLine[] }) {
  const { t } = useI18n()
  const queryClient = useQueryClient()
  const failed = lines.filter((line): line is Extract<TeamLine, { status: 'failed' }> => line.status === 'failed')
  const copies = lines.filter((line): line is Extract<TeamLine, { status: 'ready' }> => line.status === 'ready' && hasReplicaNotice(line.source))
  if (failed.length === 0 && copies.length === 0) return null
  const causes = [...new Set(failed.map((line) => failureText(t, line.failure.error)))]
  const readAgain = (): void => {
    for (const line of [...failed, ...copies]) void queryClient.invalidateQueries({ queryKey: [...TEAM_KEY, line.org, line.team] })
  }
  return (
    <div className="us-notices">
      {failed.length === 0 ? null : (
        <div className="us-notice is-failed" role="status">
          <p>
            {t.talk.teamsMissing} <b>{failed.map((line) => line.label).join(', ')}</b>. {causes.join(' ')}
          </p>
        </div>
      )}
      {copies.map((line) => (
        <div key={`${line.org}/${line.team}`} className="us-notice is-copy">
          <b>{line.label}</b>
          <ReplicaNotice source={line.source} />
        </div>
      ))}
      <button type="button" className="btn small" onClick={readAgain}>
        {t.talk.readAgain}
      </button>
    </div>
  )
}
