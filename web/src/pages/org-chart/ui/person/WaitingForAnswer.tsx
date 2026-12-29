import { awaitedBy, type MemberInTeam } from '@/entities/presence'
import { Asks } from '@/entities/participant'

/** When the member waits for the viewer's answer: the request that holds them up, as a card over the page, with the way to answer it. */
export function WaitingForAnswer({ memberships }: { memberships: readonly MemberInTeam[] }) {
  return <Asks awaited={awaitedBy(memberships)} />
}
