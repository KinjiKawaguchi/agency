import { useQueryClient, type QueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import { seatClaimsCalls, type WaitingClaim } from '@/api/calls/seatClaims'
import { isAnswerLost } from '@/api/answerLost'
import { useApi } from '@/api/context'
import { answerKey } from './claimRules'

export type ClaimAnswer = 'confirm' | 'reject'

/** How the owner's answer to a waiting claim came out: it was taken, it waits for the root key's signature, or it was not taken. An answer that did not come is none of these. */
export type ClaimOutcome = 'confirmed' | 'rejected' | 'held' | 'failed'

export interface ClaimAnswers {
  /** One answer per seat, even if a new code arrives while the answer is being sent. */
  sending: ReadonlyMap<string, { code: string; answer: ClaimAnswer }>
  /** By `answerKey`. */
  outcomes: ReadonlyMap<string, ClaimOutcome>
  confirm: (claim: WaitingClaim) => void
  reject: (claim: WaitingClaim) => void
}

/** The claims last seen listed, by the client that read them: the menu, the chart and the pages all look, and the first of them to miss a claim reads the people again, once. */
const lastListed = new WeakMap<QueryClient, readonly WaitingClaim[]>()

/**
 * Reads an org's people again once a claim that was listed is gone: it may have made a member, at the node's own prompt or elsewhere. What was listed outlives the part that
 * saw it, so a claim that went while the viewer was on another screen is noticed when they come back.
 */
export function useReadPeopleWhenGone(claims: readonly WaitingClaim[] | undefined): void {
  const queries = useQueryClient()
  useEffect(() => {
    if (claims === undefined) return
    const now = new Set(claims.map(answerKey))
    const gone = (lastListed.get(queries) ?? []) /* stand-in-ok(index): what this code saw before, nothing the first time */.filter((claim) => !now.has(answerKey(claim)))
    lastListed.set(queries, claims)
    for (const org of new Set(gone.map((claim) => claim.org))) void queries.invalidateQueries({ queryKey: ['members', org] })
  }, [claims, queries])
}

/** Sends the owner's answers to the waiting claims. After each, whatever came of it, the claims and the people are read again, since what was read may no longer be so. */
export function useClaimAnswers(): ClaimAnswers {
  const api = useApi()
  const queries = useQueryClient()
  const [sending, setSending] = useState<ReadonlyMap<string, { code: string; answer: ClaimAnswer }>>(new Map())
  const [outcomes, setOutcomes] = useState<ReadonlyMap<string, ClaimOutcome>>(new Map())
  // The state is drawn a moment later, and a second press must not send a second answer.
  const inFlight = useRef(sending)
  const keep = (key: string, outcome: ClaimOutcome | undefined) =>
    setOutcomes((kept) => new Map([...kept].filter(([one]) => one !== key).concat(outcome === undefined ? [] : [[key, outcome]])))

  const send = async (claim: WaitingClaim, answer: ClaimAnswer, call: () => Promise<ClaimOutcome>) => {
    const { org } = claim
    const key = answerKey(claim)
    if (inFlight.current.has(claim.id)) return
    inFlight.current = new Map(inFlight.current).set(claim.id, { code: claim.pairingCode, answer })
    setSending(inFlight.current)
    keep(key, undefined)
    const peopleReadAt = () => queries.getQueryState(['members', org])?.dataUpdatedAt
    const before = peopleReadAt()
    const outcome = await call().catch((error: unknown): ClaimOutcome | undefined => (isAnswerLost(error) ? undefined : 'failed'))
    keep(key, outcome)
    await Promise.all([queries.invalidateQueries({ queryKey: ['claims'] }), queries.invalidateQueries({ queryKey: ['members', org] })])
    // Once the people are read again, a held confirmation is what they list: the answer kept here says so no longer, so that one signed or refused since does not go on being said.
    if (outcome === 'held' && peopleReadAt() !== before) keep(key, undefined)
    inFlight.current = new Map([...inFlight.current].filter(([id]) => id !== claim.id))
    setSending(inFlight.current)
  }

  const calls = () => api.calls(seatClaimsCalls)
  return {
    sending,
    outcomes,
    confirm: (claim) => void send(claim, 'confirm', async () => ((await calls().confirmClaim(claim.id, claim.pairingCode)) === 'held' ? 'held' : 'confirmed')),
    reject: (claim) =>
      void send(claim, 'reject', async () => {
        await calls().rejectClaim(claim.id)
        return 'rejected'
      }),
  }
}
