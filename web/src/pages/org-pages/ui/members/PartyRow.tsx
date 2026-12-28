import type { OrgParty } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Button } from '@/shared/ui/button'
import { Info } from '@/shared/ui/info'
import { StandingBadge } from './standing'
import type { Place } from './usePlaces'
import '@/i18n/areas/members'

interface PartyRowProps {
  party: OrgParty
  place: Place
  standing: 'notJoined' | 'outside'
  /** The members' names by their ids, for who answers. */
  names: ReadonlyMap<string, string>
}

/** A seat no one has taken, or an external party: where it is, and behind the ⓘ what to ask it about and who answers for it. */
function PartyLine({ party, place, standing, names }: PartyRowProps) {
  const text = useI18n().t.members
  return (
    <>
      <span className="mb-empty">
        <Icon name="person" />
      </span>
      <span className="mb-who">
        <b>{party.label}</b>
        {place.shown === undefined ? null : <span className="mb-place">{place.shown}</span>}
      </span>
      <Info label={text.about(party.label)}>
        <span className="mb-asks">{party.askAbout.length === 0 ? text.noTopics : text.askAbout(party.askAbout.join(', '))}</span>
        <span className="mb-asks">{party.answeredBy.length === 0 ? text.ownerAnswers : text.answeredBy(party.answeredBy.map((id) => names.get(id) ?? id).join(', '))}</span>
      </Info>
      <StandingBadge standing={standing} />
    </>
  )
}

export const OutsideRow = (props: Omit<PartyRowProps, 'standing'>) => (
  <div className="mb-row">
    <PartyLine {...props} standing="outside" />
  </div>
)

/** A seat, and the button to invite someone to it, there only where `onInvite` is given. */
export function SeatRow({ onInvite, ...props }: Omit<PartyRowProps, 'standing'> & { onInvite: (() => void) | undefined }) {
  const word = useI18n().t.members.invite(props.party.label)
  return (
    <div className="mb-row">
      <PartyLine {...props} standing="notJoined" />
      {onInvite === undefined ? null : (
        <Button variant="ghost" size="icon" title={word} aria-label={word} onClick={onInvite}>
          <Icon name="person-add" />
        </Button>
      )}
    </div>
  )
}
