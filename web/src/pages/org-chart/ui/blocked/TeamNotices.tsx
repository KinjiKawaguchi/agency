import { useQueryClient } from '@tanstack/react-query'
import { failureText } from '@/api/failure'
import { TEAM_KEY } from '@/api/queries'
import { useI18n } from '@/i18n'
import { hasReplicaNotice, ReplicaNotice } from '@/shared/ReplicaNotice'
import type { TeamLine } from './blockedOf'
import '@/i18n/areas/orgUnits'
import '@/i18n/areas/talk'

/**
 * What is said of the teams that could not be read as they are, above the work that cannot move. A team that failed is named, and its blocked work is said not to be
 * here, with why; a team shown as a copy says how old the copy is and why it was not refreshed. One button reads them all again. A team being read has no line, and a team
 * read from its own node has nothing to say.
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
    <div className="unit-blocked-notices">
      {failed.length === 0 ? null : (
        <div className="unit-blocked-notice is-failed" role="status">
          <p>
            {t.orgUnits.page.blockedMissing} <b>{failed.map((line) => line.label).join(', ')}</b>
            {t.orgUnits.page.blockedMissingEnd}
            {causes.join(' ')}
          </p>
        </div>
      )}
      {copies.map((line) => (
        <div key={`${line.org}/${line.team}`} className="unit-blocked-notice is-copy">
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
