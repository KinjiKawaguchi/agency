import { useNavigate } from '@tanstack/react-router'
import { createContext, useEffect, useRef, useState } from 'react'
import type { WaitingClaim } from '@/api/calls/seatClaims'
import { answerKey } from './claimRules'
import type { WaitingClaims } from './useWaitingClaims'

const NOBODY: readonly WaitingClaim[] = []

/** Those who waited on the page of the approvals that has just ended, for the members to show who of them is in now. */
export const WhoWaited = createContext<readonly WaitingClaim[]>(NOBODY)

/**
 * Once nobody waits any more the page of the approvals is gone and the members stand in its place. The address then names them, so that the next person who waits does not take them away again
 * from under the viewer, with a link that was just made. What it gives is who waited there, until another page is opened. Only a list that was read ends the page, never one that could not be.
 */
export function useEndOfApprovals({ page, org, open, claims }: { /** The page the address names. */ page: string; org: string | undefined; /** The page that is open. */ open: string; claims: WaitingClaims }): readonly WaitingClaim[] {
  const navigate = useNavigate()
  const seen = useRef(NOBODY)
  const [waited, setWaited] = useState(NOBODY)
  const listed = claims.status === 'read' && claims.claims.length > 0 ? claims.claims : NOBODY
  const hasEnded = page === 'approvals' && open === 'members' && ((claims.status === 'read' && claims.claims.length === 0) || claims.status === 'none')
  useEffect(() => {
    if (page !== 'approvals') {
      seen.current = NOBODY
      if (page !== 'members') setWaited(NOBODY)
    } else if (open === 'approvals') {
      setWaited(NOBODY)
      const known = new Set(seen.current.map(answerKey))
      seen.current = [...seen.current, ...listed.filter((claim) => !known.has(answerKey(claim)))]
    } else if (hasEnded) {
      setWaited(seen.current)
      void navigate({ to: '/org/{-$org}/{-$unit}', params: { org: undefined, unit: undefined }, search: { page: 'members', ...(org === undefined ? {} : { org }) }, replace: true })
    }
  }, [page, org, open, listed, hasEnded, navigate])
  return waited
}
