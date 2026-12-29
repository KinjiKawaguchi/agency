import { Link } from '@tanstack/react-router'
import { useRequestLink } from '@/shared/lib/requestLink'
import { requestKey } from '@/api/teams'
import { useI18n } from '@/i18n'
import { awaitedBy, type MemberInTeam } from '@/entities/presence'
import '@/i18n/areas/unitParticipants'

/** When the member waits for the viewer's answer: the title of the request that holds them up, a link to it, and how many more there are. */
export function WaitingForAnswer({ memberships }: { memberships: readonly MemberInTeam[] }) {
  const { t } = useI18n()
  const words = t.unitParticipants.person
  const [first, ...more] = awaitedBy(memberships)
  const link = useRequestLink(first === undefined ? '' : requestKey(first.team.view, first.request))
  if (first === undefined) return null
  return (
    <p className="person-awaited">
      <Link {...link}>
        {words.waitingForAnswer(first.request.title)}
      </Link>
      {more.length === 0 ? null : <span className="muted"> {words.moreRequests(more.length)}</span>}
    </p>
  )
}
