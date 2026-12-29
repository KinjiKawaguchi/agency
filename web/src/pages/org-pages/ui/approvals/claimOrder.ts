import { useState } from 'react'
import type { WaitingClaim } from '@/api/calls/seatClaims'
import { answerKey } from './claimRules'

export interface ShownClaim {
  claim: WaitingClaim
  /** The node lists it no longer: it was answered, here or elsewhere, or a newer link took its place. */
  isGone: boolean
}

/** The cards after the node was read again: those there are, in their order, whether or not they still wait, and after them those that came. */
export function cardsOf(shown: readonly WaitingClaim[], listed: readonly WaitingClaim[]): readonly ShownClaim[] {
  const now = new Map(listed.map((claim) => [answerKey(claim), claim]))
  const before = new Set(shown.map(answerKey))
  return [
    ...shown.map((claim) => ({ claim: now.get(answerKey(claim)) ?? claim, isGone: !now.has(answerKey(claim)) })),
    ...listed.filter((claim) => !before.has(answerKey(claim))).map((claim) => ({ claim, isGone: false })),
  ]
}

/**
 * The cards of the page while it is open. None of them ever moves up or down: a card that is answered stays where it was, without its buttons, since the next one would come under the pointer
 * with its own, and a second press would let in somebody whose code nobody compared.
 */
export function useClaimCards(listed: readonly WaitingClaim[]): readonly ShownClaim[] {
  const [shown, setShown] = useState(listed)
  const cards = cardsOf(shown, listed)
  if (cards.length > shown.length) setShown(cards.map(({ claim }) => claim))
  return cards
}

/** The cards in the parts they are drawn in: those of one org that stand together. One that comes later is the start of a new part, so that it moves none of the others. */
export function byOrg(cards: readonly ShownClaim[]): readonly { org: string; cards: readonly ShownClaim[] }[] {
  return cards.reduce<readonly { org: string; cards: readonly ShownClaim[] }[]>((parts, card) => {
    const last = parts.at(-1)
    return last?.org === card.claim.org ? [...parts.slice(0, -1), { org: last.org, cards: [...last.cards, card] }] : [...parts, { org: card.claim.org, cards: [card] }]
  }, [])
}
