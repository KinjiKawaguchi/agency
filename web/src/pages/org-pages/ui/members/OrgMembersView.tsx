import { useState } from 'react'
import type { WaitingClaim } from '@/api/calls/seatClaims'
import type { OrgMembers, OrgParty } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { describeChange } from '@/rootchange/describe'
import { useHeldNames } from '@/rootchange/useHeldNames'
import { ClaimLinkSheet } from './ClaimLinkSheet'
import { isConfirmationOf } from '../approvals/claimRules'
import { MemberCard } from './MemberCard'
import { PartyList } from './PartyList'
import { SeatList } from './SeatList'
import { useClaimAnswers } from '../approvals/useClaimAnswers'
import { WaitingClaims } from '../approvals/WaitingClaims'
import '@/i18n/areas/members'

interface Props {
  members: OrgMembers
  /** The people of this org who wait for the owner; `undefined` while the node has not answered, and then no claim link is offered. */
  claims: readonly WaitingClaim[] | undefined
}

/** What the node says of one org's people: those who wait for the owner, its members, the seats that are open, the external parties, and the changes that wait for the root key. */
export function OrgMembersView({ members, claims }: Props) {
  const { t, fmt } = useI18n()
  const text = t.members
  const names = new Map(members.members.map((member) => [member.id, member.label]))
  const held = members.held ?? [] /* stand-in-ok(optional): the node leaves `held` out when nothing waits, in an answer that has come */
  const heldNames = useHeldNames(held)
  const answers = useClaimAnswers(members.org)
  const [linkFor, setLinkFor] = useState<OrgParty>()
  const waiting = claims ?? [] /* stand-in-ok(routing): the claims to draw cards for; a list not read draws none, and the screen above says it could not be read */
  // A confirmation that a waiting claim's card already says is not said again.
  const listed = held.filter((change) => !waiting.some((claim) => isConfirmationOf(change, claim)))
  const seatName = (id: string) => members.seats.find((seat) => seat.id === id)?.label ?? id
  // A newer link ends the claim made with the older one, so a seat someone waits for offers none.
  const offersLink = (seat: OrgParty) => members.canInvite === true && claims !== undefined && !claims.some((claim) => claim.seat === seat.id)
  return (
    <>
      {waiting.length === 0 ? null : (
        <section className="mb-section">
          <h2 className="sub-head">{text.claims.heading}</h2>
          <WaitingClaims claims={waiting} held={held} answers={answers} />
        </section>
      )}
      <section className="mb-section">
        <h2 className="sub-head">{text.members}</h2>
        {members.members.length === 0 ? (
          <p className="muted">{text.noMembers}</p>
        ) : (
          <ul className="mb-list">
            {members.members.map((member) => (
              <MemberCard key={member.id} member={member} />
            ))}
          </ul>
        )}
      </section>
      <section className="mb-section">
        <h2 className="sub-head">{text.seats}</h2>
        <SeatList
          org={members.org}
          seats={members.seats}
          labels={names}
          empty={text.noSeats}
          actionOf={(seat) =>
            offersLink(seat) ? (
              <button type="button" className="btn" onClick={() => setLinkFor(seat)}>
                {text.link.make}
              </button>
            ) : null
          }
        />
      </section>
      <section className="mb-section">
        <h2 className="sub-head">{text.externals}</h2>
        <PartyList parties={members.externals} labels={names} empty={text.noExternals} />
      </section>
      {listed.length === 0 && held.length > 0 ? null : (
        <section className="mb-section">
          <h2 className="sub-head">{text.held}</h2>
          {listed.length === 0 ? (
            <p className="muted">{text.noneHeld}</p>
          ) : (
            <>
              <p className="muted">{text.heldLead}</p>
              <ul className="mb-list">
                {listed.map((change) => (
                  // A claim names its seat by id; the seat is on this screen by its name.
                  <li key={change.id}>
                    {text.heldAt(describeChange(change.kind === 'claimSeat' ? { ...change, member: seatName(change.member) } : change, t.desk.rootChanges, heldNames), fmt.relative(change.receivedAt, t.time.justNow))}
                  </li>
                ))}
              </ul>
            </>
          )}
        </section>
      )}
      {linkFor === undefined ? null : <ClaimLinkSheet org={members.org} seat={linkFor} onClose={() => setLinkFor(undefined)} />}
    </>
  )
}
