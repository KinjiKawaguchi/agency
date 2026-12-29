import { useId, useState } from 'react'
import type { OrgMember } from '@/api/clientApi'
import { memberNamed, WhoCard } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Face } from '@/people/Face'
import { Badge } from '@/shared/ui/badge'
import { Fold } from '@/shared/ui/fold'
import { Info } from '@/shared/ui/info'
import { PlainButton } from '@/shared/ui/plain-button'
import { StandingBadge, standingOf } from './standing'
import type { Place } from './usePlaces'
import '@/i18n/areas/members'

/** One member of the org. Pressed, it opens in its place what they sign with, and what this node says of their sign-in. */
export function MemberRow({ org, member, place }: { org: string; member: OrgMember; place: Place }) {
  const text = useI18n().t.members
  const [isOpen, setOpen] = useState(false)
  const more = useId()
  const standing = standingOf(member)
  return (
    <>
      <PlainButton look="row" className="mb-row" aria-expanded={isOpen} aria-controls={more} onClick={() => setOpen(!isOpen)}>
        <WhoCard who={memberNamed(org, { id: member.id, label: member.label, kind: 'person' })}>
          <Face label={member.label} kind="human" />
          <span className="mb-who">
            <b>{member.label}</b>
            {place.shown === undefined ? null : <span className="mb-place">{place.shown}</span>}
          </span>
        </WhoCard>
        {member.role === 'answerer' ? <Badge variant="outline">{text.answersOnly}</Badge> : null}
        {standing === 'joined' ? null : <StandingBadge standing={standing} />}
        <span className="mb-turn">
          <Icon name="open" />
        </span>
      </PlainButton>
      <div id={more}>
        <Fold isOpen={isOpen}>
          <MemberDetails member={member} />
        </Fold>
      </div>
    </>
  )
}

function MemberDetails({ member }: { member: OrgMember }) {
  const { t, fmt } = useI18n()
  const text = t.members
  return (
    <ul className="mb-details">
      {member.isHosted ? <li>{text.hosted}</li> : null}
      {member.hasSignIn === undefined ? null : member.hasSignIn ? (
        <li>{text.signIn.set}</li>
      ) : (
        <li>
          {text.signIn.unset}
          <Info label={text.signIn.about}>{text.signIn.why}</Info>
        </li>
      )}
      {member.devices.length === 0 ? <li>{text.noDevices}</li> : null}
      {member.devices.map((device) => (
        <li key={device.id}>
          <Icon name="devices" />
          <span>{text.device(device.label, text.keyKinds[device.keyKind], fmt.relative(device.addedAt, t.time.justNow))}</span>
        </li>
      ))}
    </ul>
  )
}
