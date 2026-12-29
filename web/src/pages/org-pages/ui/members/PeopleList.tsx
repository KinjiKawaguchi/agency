import type { ReactNode } from 'react'
import type { WaitingClaim } from '@/api/calls/seatClaims'
import type { OrgMembers } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { contains } from '../find/pageSearch'
import { NotFound } from '../find/Find'
import { MemberRow } from './MemberRow'
import { OutsideRow, SeatRow, type KeepOrg } from './PartyRow'
import { isOf, standingOf, type Standing, type StandingFilter } from './standing'
import { ChartUnread, namesUnits, textOf, useChart, usePlaceOf, type Place } from './usePlaces'
import '@/i18n/areas/members'

interface Props {
  members: OrgMembers
  /** The people of this org who wait for the owner; `undefined` while the node has not answered, and then no claim link is offered. */
  claims: readonly WaitingClaim[] | undefined
  words: string
  filter: StandingFilter
  onKeep: KeepOrg
}

interface Listed {
  key: string
  standing: Standing
  label: string
  place: Place
  row: ReactNode
}

/** Everyone the org knows, in one list: its members, the seats no one has taken, and the external parties. */
export function PeopleList({ members, claims, words, filter, onKeep }: Props) {
  const text = useI18n().t.members
  const chart = useChart(members.org, namesUnits(members))
  const placeOf = usePlaceOf(chart)
  const names = new Map(members.members.map((member) => [member.id, member.label]))
  // A newer link ends the claim made with the older one, so a seat someone waits for offers none; nor does any while the claims have not been read.
  const canInvite = (seat: string) => members.canInvite === true && claims !== undefined && !claims.some((claim) => claim.seat === seat)
  const everyone: readonly Listed[] = [
    ...members.members.map((member): Listed => {
      const place = placeOf(member)
      return { key: `member-${member.id}`, standing: standingOf(member), label: member.label, place, row: <MemberRow org={members.org} member={member} place={place} /> }
    }),
    ...members.seats.map((seat): Listed => {
      const place = placeOf(seat)
      return { key: `seat-${seat.id}`, standing: 'notJoined', label: seat.label, place, row: <SeatRow org={members.org} party={seat} place={place} names={names} canInvite={canInvite(seat.id)} onKeep={onKeep} /> }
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
      {/* A row that does not fit what is looked for is hidden and stays: a link just made in it is not lost. */}
      <ul className="mb-list" aria-label={text.members}>
        {everyone.map((one) => (
          <li key={one.key} hidden={!isShown(one)}>
            {one.row}
          </li>
        ))}
      </ul>
      {everyone.some(isShown) ? null : <NotFound />}
    </>
  )
}
