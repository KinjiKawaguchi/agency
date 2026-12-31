import { use, type ReactNode } from 'react'
import type { WaitingClaim } from '@/api/calls/seatClaims'
import type { OrgMembers } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { completeOf } from '@/reading/reading'
import { Fold } from '@/shared/ui/fold'
import { isWhoWaited } from '../approvals/claimRules'
import { WhoWaited } from '../approvals/useEndOfApprovals'
import { contains } from '../find/pageSearch'
import { NotFound } from '../find/Find'
import { MemberRow } from './MemberRow'
import { OutsideRow, SeatRow, type KeepOrg } from './PartyRow'
import { isOf, standingOf, type Standing, type StandingFilter } from './standing'
import { ChartUnread, textOf, useChartOf, type Place } from './usePlaces'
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
  /** Whether the viewer has just let them in. */
  isNew?: boolean
  row: ReactNode
}

/** Everyone the org knows, in one list: its members, the seats no one has taken, and the external parties. */
export function PeopleList({ members, claims, words, filter, onKeep }: Props) {
  const text = useI18n().t.members
  const { chart, placeOf } = useChartOf(members.org, members)
  const waited = use(WhoWaited)
  // The chart says who the viewer is, too.
  const viewer = completeOf(chart)?.viewer
  const names = new Map(members.members.map((member) => [member.id, member.label]))
  // A newer link ends the claim made with the older one, so a seat someone waits for offers none; nor does any while the claims have not been read.
  const canInvite = (seat: string) => members.canInvite === true && claims !== undefined && !claims.some((claim) => claim.seat === seat)
  const everyone: readonly Listed[] = [
    ...members.members.map((member): Listed => {
      const place = placeOf({ member: member.id, unit: member.unit, department: member.department })
      return { key: `member-${member.id}`, standing: standingOf(member), label: member.label, place, isNew: waited.some((claim) => isWhoWaited(members.org, member, claim)), row: <MemberRow org={members.org} member={member} place={place} isViewer={viewer === member.id} /> }
    }),
    ...members.seats.map((seat): Listed => {
      const place = placeOf(seat)
      return { key: `seat-${seat.id}`, standing: 'notJoined', label: seat.label, place, row: <SeatRow org={members.org} party={seat} place={place} names={names} canInvite={canInvite(seat.id)} onKeep={onKeep} /> }
    }),
    ...members.externals.map((party): Listed => {
      // Someone outside is in no unit, and that does not put them at the top of the org.
      const place = party.unit === undefined && party.department === undefined ? {} : placeOf(party)
      return { key: `outside-${party.id}`, standing: 'outside', label: party.label, place, row: <OutsideRow party={party} place={place} names={names} /> }
    }),
  ]
  const isShown = ({ standing, label, place }: Listed) => isOf(standing, filter) && contains(textOf(label, place), words)
  if (everyone.length === 0) return <p className="muted">{text.noMembers}</p>
  return (
    <>
      <ChartUnread chart={chart} />
      {/* A row that does not fit what is looked for folds away and stays: a link just made in it is not lost. */}
      <ul className="mb-list" aria-label={text.members}>
        {everyone.map((one) => (
          <li key={one.key} className={one.isNew === true ? 'mb-new' : undefined} aria-hidden={!isShown(one) || undefined}>
            <Fold isOpen={isShown(one)}>{one.row}</Fold>
          </li>
        ))}
      </ul>
      {everyone.some(isShown) ? null : <NotFound />}
    </>
  )
}
