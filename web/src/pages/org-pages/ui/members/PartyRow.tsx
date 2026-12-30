import { useEffect, useId, useRef, useState, type KeyboardEvent } from 'react'
import type { OrgParty } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Button } from '@/shared/ui/button'
import { Fold } from '@/shared/ui/fold'
import { Info } from '@/shared/ui/info'
import { lazyPage } from '@/shared/lib/lazyPage'
import { Skeleton } from '@/shared/Skeleton'
import { StandingBadge } from './standing'
import { PlaceLine, type Place } from './usePlaces'
import '@/i18n/areas/members'

const InviteForm = lazyPage(() => import('@/features/invite-seat').then((module) => ({ default: module.InviteForm })), () => <Skeleton kind="short" />)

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
      <span className="mb-party">
        <span className="mb-who">
          <b>{party.label}</b>
          <PlaceLine place={place} />
        </span>
        <Info label={text.about(party.label)}>
          <b className="mb-asks">{party.askAbout.length === 0 ? text.noTopics : text.askAbout(party.askAbout)}</b>
          <span className="mb-asks">{(standing === 'outside' ? text.answers.outside : text.answers.seat)(party.label, party.answeredBy.length === 0 ? text.owner : text.names(party.answeredBy.map((id) => names.get(id) ?? id)))}</span>
        </Info>
      </span>
      <StandingBadge standing={standing} />
    </>
  )
}

export const OutsideRow = (props: Omit<PartyRowProps, 'standing'>) => (
  <div className="mb-row">
    <PartyLine {...props} standing="outside" />
  </div>
)

/** Keeps an org's rows on the page, until what it returns is called. */
export type KeepOrg = (org: string) => () => void

/**
 * A seat, and the way to invite someone to it where the node offers one. The form is there only while it is open: the link it makes is a secret the node answers once, and closing it lets go
 * of it. One that is open stays when the offer goes, so that a link just made can still be copied. Escape pressed in the form closes it, also while the link is being made: the node may make it
 * all the same, and the form does not wait for it.
 */
export function SeatRow({ org, canInvite, onKeep, ...props }: Omit<PartyRowProps, 'standing'> & { org: string; canInvite: boolean; onKeep: KeepOrg }) {
  const { t } = useI18n()
  const [isOpen, setOpen] = useState(false)
  const form = useId()
  const opener = useRef<HTMLButtonElement>(null)
  useEffect(() => (isOpen ? onKeep(org) : undefined), [isOpen, org, onKeep])
  const closeOnEscape = (event: KeyboardEvent<HTMLElement>) => {
    if (event.key !== 'Escape' || !isOpen || event.nativeEvent.isComposing) return
    // The key is taken here: nothing else on the page closes with it.
    event.stopPropagation()
    // An explanation of the row that is open is the browser's to close, and the form stays under it.
    if (event.currentTarget.parentElement?.querySelector("[data-slot='info'][aria-expanded='true']")) return
    event.preventDefault()
    opener.current?.focus()
    setOpen(false)
  }
  const word = isOpen ? t.icons.words.close : t.members.invite(props.party.label)
  return (
    <>
      <div className="mb-row">
        <PartyLine {...props} standing="notJoined" />
        {canInvite || isOpen ? (
          <Button ref={opener} variant="ghost" size="icon" title={word} aria-label={word} aria-expanded={isOpen} aria-controls={form} onClick={() => setOpen(!isOpen)}>
            <Icon name={isOpen ? 'close' : 'person-add'} />
          </Button>
        ) : null}
      </div>
      <div id={form} onKeyDown={closeOnEscape}>
        <Fold isOpen={isOpen}>{isOpen ? <InviteForm org={org} seat={props.party} /> : null}</Fold>
      </div>
    </>
  )
}
