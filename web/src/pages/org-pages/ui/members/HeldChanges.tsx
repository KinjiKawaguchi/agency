import type { WaitingClaim } from '@/api/calls/seatClaims'
import type { OrgMembers } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { describeChange } from '@/rootchange/describe'
import { useHeldNames } from '@/rootchange/useHeldNames'
import { Info } from '@/shared/ui/info'
import { isConfirmationOf } from '../approvals/claimRules'
import '@/i18n/areas/members'
import '@/i18n/areas/rootChanges'

/** The changes that wait for the root key, while there are any. A confirmation that a waiting claim's card says is not said again. */
export function HeldChanges({ members, claims }: { members: OrgMembers; claims: readonly WaitingClaim[] | undefined }) {
  const { t, fmt } = useI18n()
  const text = t.members
  const held = members.held ?? [] /* stand-in-ok(optional): the node leaves `held` out when nothing waits, in an answer that has come */
  const names = useHeldNames(held)
  const listed = held.filter((change) => claims === undefined || !claims.some((claim) => isConfirmationOf(change, claim)))
  const seatName = (id: string) => members.seats.find((seat) => seat.id === id)?.label ?? id
  if (listed.length === 0) return null
  return (
    <section className="mb-held">
      <div className="mb-held-head">
        <h3>
          <Icon name="clock" />
          {text.held}
        </h3>
        <Info label={text.aboutHeld}>{text.heldLead}</Info>
      </div>
      <ul>
        {listed.map((change) => (
          // A claim names its seat by id; the seat is on this page by its name.
          <li key={change.id}>{text.heldAt(describeChange(change.kind === 'claimSeat' ? { ...change, member: seatName(change.member) } : change, t.rootChanges, names), fmt.relative(change.receivedAt, t.time.justNow))}</li>
        ))}
      </ul>
    </section>
  )
}
