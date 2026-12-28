import { useState, type ReactNode } from 'react'
import type { WaitingClaim } from '@/api/calls/seatClaims'
import type { OrgMembers, OrgParty } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { DecideSheet } from '@/shared/sheet'
import { contains } from '../find/pageSearch'
import { NotFound } from '../find/Find'
import { InviteForm } from './InviteForm'
import { MemberRow } from './MemberRow'
import { OutsideRow, SeatRow } from './PartyRow'
import { isOf, standingOf, type Standing, type StandingFilter } from './standing'
import { ChartUnread, namesUnits, textOf, useChart, usePlaceOf, type Place } from './usePlaces'
import '@/i18n/areas/members'

interface Props {
  members: OrgMembers
  /** The people of this org who wait for the owner; `undefined` while the node has not answered, and then no claim link is offered. */
  claims: readonly WaitingClaim[] | undefined
  words: string
  filter: StandingFilter
}

interface Listed {
  key: string
  standing: Standing
  label: string
  place: Place
  row: ReactNode
}

/** Everyone the org knows, in one list: its members, the seats no one has taken, and the external parties. */
export function PeopleList({ members, claims, words, filter }: Props) {
  const text = useI18n().t.members
  const chart = useChart(members.org, namesUnits(members))
  const placeOf = usePlaceOf(chart)
  const [invited, setInvited] = useState<OrgParty>()
  const names = new Map(members.members.map((member) => [member.id, member.label]))
  // A newer link ends the claim made with the older one, so a seat someone waits for offers none; nor does any while the claims have not been read.
  const canInvite = (seat: string) => members.canInvite === true && claims !== undefined && !claims.some((claim) => claim.seat === seat)
  const everyone: readonly Listed[] = [
    ...members.members.map((member): Listed => {
      const place = placeOf(member)
      return { key: `member-${member.id}`, standing: standingOf(member), label: member.label, place, row: <MemberRow member={member} place={place} /> }
    }),
    ...members.seats.map((seat): Listed => {
      const place = placeOf(seat)
      return { key: `seat-${seat.id}`, standing: 'notJoined', label: seat.label, place, row: <SeatRow party={seat} place={place} names={names} onInvite={canInvite(seat.id) ? () => setInvited(seat) : undefined} /> }
    }),
    ...members.externals.map((party): Listed => {
      const place = placeOf(party)
      return { key: `outside-${party.id}`, standing: 'outside', label: party.label, place, row: <OutsideRow party={party} place={place} names={names} /> }
    }),
  ]
  const isShown = ({ standing, label, place }: Listed) => isOf(standing, filter) && contains(textOf(label, place), words)
  if (everyone.length === 0) return <p className="muted">{text.noMembers}</p>
  return (
    <>
      <ChartUnread chart={chart} />
      {/* A row that does not fit what is looked for is hidden and stays: one that was opened is still open when it is back. */}
      <ul className="mb-list" aria-label={text.members}>
        {everyone.map((one) => (
          <li key={one.key} hidden={!isShown(one)}>
            {one.row}
          </li>
        ))}
      </ul>
      {everyone.some(isShown) ? null : <NotFound />}
      {/* It stands apart from the rows, so that a link just made can still be copied when the seat offers none any more. */}
      {invited === undefined ? null : (
        <DecideSheet title={invited.label} onClose={() => setInvited(undefined)}>
          <InviteForm org={members.org} seat={invited} />
        </DecideSheet>
      )}
    </>
  )
}
