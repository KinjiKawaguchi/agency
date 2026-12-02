import { Link } from '@tanstack/react-router'
import { waitingPerTeam } from '../../desk/items'
import { useTeams } from '../../api/queries'
import { useI18n } from '../../i18n'
import { Loading, Skeleton } from '../../shared/Skeleton'
import '../../i18n/areas/unitPerson'

/**
 * What the owner's own page says in place of a state: how many requests wait for their answer in the teams of this org, and in which, as the node lists them (`mine`);
 * a team that could not be read is said, never counted as having none.
 */
export function WaitingOnYou({ org }: { org: string }) {
  const { t } = useI18n()
  const text = t.unitPerson.now.waiting
  const { me, teams, isLoading, error } = useTeams()
  if (error !== null) return <p className="muted">{text.unread}</p>
  if (me === undefined || isLoading) {
    return (
      <Loading quiet>
        <Skeleton kind="line" />
      </Loading>
    )
  }
  const perTeam = waitingPerTeam(teams, org)
  if (perTeam.length === 0) return <p className="muted">{text.none}</p>
  const count = perTeam.reduce((sum, one) => sum + one.count, 0)
  return (
    <>
      <p>{text.some(count, perTeam.map((one) => text.team(one.team.view.label, one.count)))}</p>
      <p>
        <Link className="person-waiting-link" to="/desk">{text.inbox}</Link>
      </p>
    </>
  )
}
