import { Link } from '@tanstack/react-router'
import { requestKey } from '../../api/teams'
import { useI18n } from '../../i18n'
import type { MemberInTeam } from './presence'
import { awaitedBy } from './presence'
import '../../i18n/areas/unitParticipants'

/** When the member waits for the viewer's answer: the title of the request that holds them up, a link to it in the inbox, and how many more there are. */
export function WaitingForAnswer({ memberships }: { memberships: readonly MemberInTeam[] }) {
  const { t } = useI18n()
  const words = t.unitParticipants.person
  const [first, ...more] = awaitedBy(memberships)
  if (first === undefined) return null
  return (
    <p className="person-awaited">
      <Link to="/desk" search={{ item: requestKey(first.team.view, first.request) }}>
        {words.waitingForAnswer(first.request.title)}
      </Link>
      {more.length === 0 ? null : <span className="muted"> {words.moreRequests(more.length)}</span>}
    </p>
  )
}
