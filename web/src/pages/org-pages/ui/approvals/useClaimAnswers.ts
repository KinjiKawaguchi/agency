import { useQueryClient, type QueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import { seatClaimsCalls, type WaitingClaim } from '@/api/calls/seatClaims'
import { isAnswerLost } from '@/api/answerLost'
import { useApi } from '@/api/context'
import { answerKey } from './claimRules'

/** How the owner's answer to a waiting claim came out, where the claim is still listed: it waits for the root key's signature, or it was not taken. An answer that did not come is neither. */
export type ClaimOutcome = 'held' | 'failed'

export interface ClaimAnswers {
  /** The claims an answer is being sent for. */
  sending: ReadonlySet<string>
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

/** Sends the owner's answers to one org's waiting claims. After each, whatever came of it, the claims and the people are read again, since what was read may no longer be so. */
export function useClaimAnswers(org: string): ClaimAnswers {
  const api = useApi()
  const queries = useQueryClient()
  const [sending, setSending] = useState<ReadonlySet<string>>(new Set())
  const [outcomes, setOutcomes] = useState<ReadonlyMap<string, ClaimOutcome>>(new Map())
  // The state is drawn a moment later, and a second press must not send a second answer.
  const inFlight = useRef(new Set<string>())
  const keep = (key: string, outcome: ClaimOutcome | undefined) =>
    setOutcomes((kept) => new Map([...kept].filter(([one]) => one !== key).concat(outcome === undefined ? [] : [[key, outcome]])))

  const send = async (claim: WaitingClaim, call: () => Promise<ClaimOutcome | undefined>) => {
    if (inFlight.current.has(claim.id)) return
    inFlight.current.add(claim.id)
    setSending(new Set(inFlight.current))
    keep(answerKey(claim), undefined)
    const peopleReadAt = () => queries.getQueryState(['members', org])?.dataUpdatedAt
    const before = peopleReadAt()
    const outcome = await call().catch((error: unknown): ClaimOutcome | undefined => (isAnswerLost(error) ? undefined : 'failed'))
    keep(answerKey(claim), outcome)
    await Promise.all([queries.invalidateQueries({ queryKey: ['claims'] }), queries.invalidateQueries({ queryKey: ['members', org] })])
    // Once the people are read again, a held confirmation is what they list: the answer kept here says so no longer, so that one signed or refused since does not go on being said.
    if (outcome === 'held' && peopleReadAt() !== before) keep(answerKey(claim), undefined)
    inFlight.current.delete(claim.id)
    setSending(new Set(inFlight.current))
  }

  const calls = () => api.calls(seatClaimsCalls)
  return {
    sending,
    outcomes,
    confirm: (claim) => void send(claim, async () => ((await calls().confirmClaim(claim.id, claim.pairingCode)) === 'held' ? 'held' : undefined)),
    reject: (claim) => void send(claim, async () => void (await calls().rejectClaim(claim.id))),
  }
}
