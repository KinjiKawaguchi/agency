import { Link } from '@tanstack/react-router'
import { useTeamStates } from '@/teams/useTeams'
import { useI18n } from '@/i18n'
import { Nothing } from '@/shared/Part'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { waitingInOrgOf } from './waiting'
import '@/i18n/areas/unitPerson'

/**
 * What the owner's own page says in place of a state: how many requests wait for their answer in the teams of this org, and in which, as the node lists them (`mine`).
 * A team that could not be read is named, and what was read is said by team, never as a total that claims to be the whole; nothing is said as none for what is not known.
 */
export function WaitingOnYou({ org }: { org: string }) {
  const { t } = useI18n()
  const text = t.unitPerson.now.waiting
  const { me, orgs, error } = useTeamStates()
  if (error !== null) return <Nothing icon="inbox">{text.unread}</Nothing>
  const waiting = me === undefined ? ({ status: 'loading' } as const) : waitingInOrgOf(orgs, org)
  if (waiting.status === 'loading') {
    return (
      <Loading quiet>
        <Skeleton kind="line" />
      </Loading>
    )
  }
  const { perTeam, unread } = waiting
  const count = perTeam.reduce((sum, one) => sum + one.count, 0)
  const counted = perTeam.map((one) => text.team(one.team, one.count))
  return (
    <>
      {unread.length > 0 ? <p>{perTeam.length === 0 ? text.teamsUnread(unread) : `${text.partial(counted)} ${text.teamsUnread(unread)}`}</p> : count === 0 ? <Nothing icon="inbox">{text.none}</Nothing> : <p>{text.some(count, counted)}</p>}
      {count === 0 ? null : (
        <p>
          <Link className="person-link" to="/desk">
            {text.inbox}
          </Link>
        </p>
      )}
    </>
  )
}
