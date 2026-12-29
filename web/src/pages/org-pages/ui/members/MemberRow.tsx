import { useId, useState } from 'react'
import type { OrgMember } from '@/api/clientApi'
import { memberNamed, WhoCard } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Face } from '@/people/Face'
import { Badge } from '@/shared/ui/badge'
import { Fold } from '@/shared/ui/fold'
import { PlainButton } from '@/shared/ui/plain-button'
import { MemberDetails } from './MemberDetails'
import { StandingBadge, standingOf } from './standing'
import { PlaceLine, type Place } from './usePlaces'
import '@/i18n/areas/members'

/** One member of the org. Pressed, it opens in its place what they sign with. */
export function MemberRow({ org, member, place, isViewer }: { org: string; member: OrgMember; place: Place; /** Whether the chart says that this is who looks at it. */ isViewer: boolean }) {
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
            <PlaceLine place={place} />
          </span>
        </WhoCard>
        {isViewer ? <Badge variant="secondary">{text.you}</Badge> : null}
        {member.role === 'answerer' ? <Badge variant="outline">{text.answersOnly}</Badge> : null}
        {standing === 'joined' ? null : <StandingBadge standing={standing} />}
        <span className="mb-turn">
          <Icon name="open" />
        </span>
      </PlainButton>
      <div id={more}>
        <Fold isOpen={isOpen}>
          <MemberDetails member={member} isViewer={isViewer} />
        </Fold>
      </div>
    </>
  )
}
