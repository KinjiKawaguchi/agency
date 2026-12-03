import { ApiError } from '../api/errors'
import { useTeams } from '../api/queries'
import { SignInExpiredError } from '../api/session'
import type { Team } from '../api/teams'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'

export type Notice = { kind: 'copy'; fetchedAt: string } | { kind: 'unread' } | { kind: 'offline' } | undefined

export interface NoticeState {
  teams: readonly Pick<Team, 'source'>[]
  isLoading: boolean
  error: Error | null
  failing: Error | null
}

const isOffline = (error: Error | null): boolean => error !== null && !(error instanceof ApiError) && !(error instanceof SignInExpiredError)

/** The one shell-level condition to say: an unreachable node takes precedence over all copies. */
export function noticeOf({ teams, isLoading, error, failing }: NoticeState): Notice {
  if (isLoading) return undefined
  if (isOffline(error) || isOffline(failing)) return { kind: 'offline' }
  const fetchedAt = teams.flatMap((team) => (team.source.kind === 'replica' && team.source.fetchedAt !== undefined ? [team.source.fetchedAt] : [])).toSorted()[0]
  if (fetchedAt !== undefined) return { kind: 'copy', fetchedAt }
  return teams.some((team) => team.source.kind === 'replica' && team.source.fetchedAt === undefined) ? { kind: 'unread' } : undefined
}

/** A fixed-height line above every screen, so an arriving read condition never moves its content. */
export function GlobalNotice() {
  const { t, fmt } = useI18n()
  const notice = noticeOf(useTeams())
  const words = notice === undefined ? undefined : notice.kind === 'offline' ? t.app.notice.offline : notice.kind === 'unread' ? t.app.notice.unread : t.app.notice.copy(fmt.dateTime(notice.fetchedAt))
  return <div className="global-notice-slot">{words === undefined ? null : <p className="global-notice" role="status"><Icon name="plug" />{words}</p>}</div>
}
