import { useRef } from 'react'
import type { WaitingClaim } from '@/api/calls/seatClaims'
import type { OrgMembers } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { failureText } from '@/api/failure'
import { membersQuery } from '@/api/lazyQueries/members'
import { Way } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { completeOf, errorOf, type Reading } from '@/reading/reading'
import { isNotTheOwner } from '@/reading/useOwnerAccess'
import { useReadDetail } from '@/reading/useRead'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { AlertMark } from '@/shared/ui/alert-mark'
import { Button } from '@/shared/ui/button'
import { Info } from '@/shared/ui/info'
import { useMediaQuery } from '@/shared/useMediaQuery'
import { Spinner } from '@/shared/ui/spinner'
import { ChartUnread, useChartOf, type Place } from '../members/usePlaces'
import type { ShownClaim } from './claimOrder'
import { answerKey, isConfirmationOf } from './claimRules'
import type { ClaimAnswers, ClaimOutcome } from './useClaimAnswers'
import '@/i18n/areas/members'

interface Props {
  org: string
  orgLabel: string
  cards: readonly ShownClaim[]
  answers: ClaimAnswers
}

/**
 * The people of an org who wait for the owner, a card each: what they want to join as, and the pairing code to compare with that person's screen, over the two answers. The cards are there at once,
 * and only the place of the answers waits for the org's people: what is read later moves no card of the orgs under it.
 */
export function ClaimCards({ org, orgLabel, cards, answers }: Props) {
  const { reading: members, failure } = useReadDetail(membersQuery(useApi(), org))
  // The list retains answered cards. A refusal also withdraws any card retained from an earlier read.
  if (isNotTheOwner(failure)) return null
  return <OrgCards {...{ org, orgLabel, cards, answers, members }} />
}

function OrgCards({ org, orgLabel, cards, answers, members }: Props & { members: Reading<OrgMembers> }) {
  const people = completeOf(members)
  const { chart, placeOf } = useChartOf(org, people)
  const placeOfClaim = (claim: WaitingClaim): Place | undefined => {
    if (people === undefined) return members.status === 'unreadable' ? undefined : { isReading: true }
    const seat = people.seats.find(({ id }) => id === claim.seat)
    return seat === undefined ? undefined : placeOf(seat)
  }
  return (
    <>
      <ChartUnread chart={chart} />
      <ul className="claims">
        {/* A newer link's claim on the same seat is another card: the code the owner is comparing never changes in place under the button. */}
        {cards.map((card) => (
          <ClaimCard key={answerKey(card.claim)} card={card} place={placeOfClaim(card.claim)} orgLabel={orgLabel} members={members} answers={answers} />
        ))}
      </ul>
    </>
  )
}

interface CardProps {
  card: ShownClaim
  /** Where the seat is, while the org still has it: one that was taken is no seat any more. */
  place: Place | undefined
  orgLabel: string
  members: Reading<OrgMembers>
  answers: ClaimAnswers
}

function ClaimCard({ card: { claim, isGone }, place, orgLabel, members, answers }: CardProps) {
  const text = useI18n().t.members.claims
  const isPhone = useMediaQuery('(max-width: 719px)')
  const outcome = answers.outcomes.get(answerKey(claim))
  // The way stays when the seat is taken, so that the card keeps its height.
  const known = useRef(place)
  if (place !== undefined && place.isReading !== true) known.current = place
  return (
    <li className="claim" aria-label={claim.seatLabel}>
      <div className="claim-name">
        <span className="claim-face">
          <Icon name="person" />
        </span>
        <span className="claim-who">
          <b>{text.wants(claim.seatLabel)}</b>
          <ClaimPlace place={place ?? known.current} />
        </span>
        <Info label={text.aboutJoining}>{text.joining(orgLabel)}</Info>
      </div>
      <div className="claim-code">
        <p>
          {text.code}
          <Info label={text.aboutCode} preferAbove={isPhone}>{text.compare}</Info>
        </p>
        <strong>{claim.pairingCode}</strong>
        <p className="claim-device">
          <Icon name="browser" />
          <span>{claim.deviceLabel}</span>
        </p>
      </div>
      <div className="claim-actions">
        {isGone || outcome === 'confirmed' || outcome === 'rejected' ? <Answered outcome={outcome} /> : <OpenAnswer claim={claim} outcome={outcome} members={members} answers={answers} />}
      </div>
    </li>
  )
}

/** Where the seat is, under what they want to join as. Nothing where the chart does not say it. */
function ClaimPlace({ place }: { place: Place | undefined }) {
  if (place?.isReading === true) return <span className="claim-place" aria-busy="true"><Skeleton kind="short" /></span>
  return place?.way === undefined ? null : <span className="claim-place"><Way way={place.way} /></span>
}

/** What became of one that waits no longer. One answered at the node or in another browser is only gone: how it was answered is not known here. */
function Answered({ outcome }: { outcome: ClaimOutcome | undefined }) {
  const { answered } = useI18n().t.members.claims
  return (
    <span className="claim-waits" role="status">
      {outcome === 'confirmed' ? <Icon name="check" /> : null}
      {outcome === 'confirmed' ? answered.confirmed : outcome === 'rejected' ? answered.rejected : answered.gone}
    </span>
  )
}

/** What the org holds for the root key says whether a confirmation was sent already, so no answer is offered before it is read. */
function OpenAnswer({ claim, outcome, members, answers }: Pick<CardProps, 'members' | 'answers'> & { claim: WaitingClaim; outcome: ClaimOutcome | undefined }) {
  const { t } = useI18n()
  if (members.status === 'unreadable') return <span className="claim-failure" role="alert">{failureText(t, errorOf(members.failures))}</span>
  if (members.status !== 'complete') return <Loading quiet><Skeleton kind="short" /></Loading>
  const held = members.value.held ?? [] /* stand-in-ok(optional): the node leaves `held` out when nothing waits, in an answer that has come */
  return <Answer claim={claim} outcome={outcome} isHeld={held.some((change) => isConfirmationOf(change, claim))} answers={answers} />
}

/**
 * The two answers. A confirmation that waits for the root key is said in place of the button that sends it. While the node asks on its own screen, that is said and no approval is offered; where an
 * approval would raise that prompt, the button is offered again.
 */
function Answer({ claim, outcome, isHeld, answers }: { claim: WaitingClaim; outcome: ClaimOutcome | undefined; isHeld: boolean; answers: ClaimAnswers }) {
  const text = useI18n().t.members
  const sending = answers.sending.get(claim.id)
  const pressed = sending?.code === claim.pairingCode ? sending.answer : undefined
  const isAsking = claim.screenPrompt === 'up'
  const isAskable = claim.screenPrompt === 'ready'
  const isWaitingForRoot = isAsking || isAskable || outcome === 'held' || isHeld
  return (
    <>
      {isWaitingForRoot ? (
        <span className="claim-waits" role="status">
          {isAsking ? (
            <>
              <Icon name="clock" />
              {text.claims.checkPrompt}
            </>
          ) : (
            <Info label={text.aboutHeld} said={text.held}>{text.claims.thenJoins}</Info>
          )}
        </span>
      ) : null}
      {isWaitingForRoot && !isAskable ? null : (
        <Button disabled={sending !== undefined} onClick={() => answers.confirm(claim)}>
          {pressed === 'confirm' ? <Spinner /> : null}
          {text.claims.confirm}
        </Button>
      )}
      <Button variant="ghost" disabled={sending !== undefined} onClick={() => answers.reject(claim)}>
        {pressed === 'reject' ? <Spinner /> : null}
        {text.claims.reject}
      </Button>
      {outcome === 'failed' ? (
        <span className="claim-failure" role="alert">
          <AlertMark />
          {text.claims.failed}
        </span>
      ) : null}
    </>
  )
}
