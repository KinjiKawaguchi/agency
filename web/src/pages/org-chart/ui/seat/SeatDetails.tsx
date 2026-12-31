import { wayTo } from '@/api/chartWay'
import type { OrgChart, OrgMembers, OrgParty } from '@/api/clientApi'
import { memberNamed, Way, WhoCard } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Face } from '@/entities/person'
import { lazyPage } from '@/shared/lib/lazyPage'
import { Nothing, Part } from '@/shared/Part'
import { Skeleton } from '@/shared/Skeleton'
import '@/i18n/areas/seatInvitation'
import './seat.css'

/** Only a root node that offers at least one of the two calls needs the invitation controls. */
const Invitation = lazyPage(() => import('./Invitation').then((module) => ({ default: module.Invitation })), () => <Skeleton kind="short" />)

interface Details {
  members: OrgMembers
  seat: OrgParty
  chart: OrgChart
}

export default function SeatDetails({ members, seat, chart, capabilities, canMakeLink }: Details & { capabilities: readonly string[]; canMakeLink: boolean }) {
  const canInvite = members.canInvite === true && (capabilities.includes('claimLinkStatus') || capabilities.includes('claimLinkMaking'))
  return (
    <>
      {canInvite ? <Invitation org={members.org} seat={seat} capabilities={capabilities} canMakeLink={canMakeLink} /> : null}
      <Answers seat={seat} members={members} chart={chart} />
    </>
  )
}

function Answers({ seat, members, chart }: Details) {
  const text = useI18n().t.seatInvitation
  const byId = new Map(members.members.map((member) => [member.id, member]))
  return (
    <>
      <Part title={text.asks} icon="chat" about={text.approval}>
        {seat.askAbout.length === 0 ? <Nothing icon="chat">{text.undecided}</Nothing> : (
          <ul className="seat-asks">{seat.askAbout.map((topic, index) => <li key={index}>{topic}</li>)}</ul>
        )}
      </Part>
      <Part title={text.relays} icon="stand-in" about={<>{text.untilJoined(seat.label)} <span>{text.approval}</span></>}>
        {seat.answeredBy.length === 0 ? <p>{text.teamOwner}</p> : (
          <ol className="seat-relays">
            {seat.answeredBy.map((id, index) => {
              const member = byId.get(id)
              if (member === undefined) return <li key={index}>{text.unknown}</li>
              const unit = member.unit ?? member.department
              const way = unit === undefined ? [chart.label] : wayTo(chart, unit)?.map((one) => one.label)
              return (
                <li key={index}>
                  <WhoCard isPressed side="bottom" className="seat-relay" who={memberNamed(members.org, { id, label: member.label, kind: 'person' })}>
                    <Face label={member.label} kind="human" size="xs" />
                    <b>{member.label}</b>
                    {way === undefined ? null : <Way way={way} />}
                  </WhoCard>
                </li>
              )
            })}
          </ol>
        )}
      </Part>
    </>
  )
}
