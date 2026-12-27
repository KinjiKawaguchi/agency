import { useQueryClient } from '@tanstack/react-query'
import { useRef } from 'react'
import type { Offer, SettingsContext } from '../../model/row'

const offerOf = (context: SettingsContext, access: { status: 'loading' | 'none' | 'unknown' | 'available' }): Offer =>
  !context.isMember || access.status === 'none' ? 'no' : access.status === 'loading' ? 'loading' : 'yes'

/**
 * What an owner's row of the settings does with the answer of the access hook of its screen: left out for a member the node hosts (and until the viewer is known), until the
 * owner's read has answered, and for anyone else; kept when the read failed, so that the owner does not lose it in an outage (its detail then says so). Once the read has
 * answered the row does not go back to waiting: a read that is made again after a failure shows as pending, and a row that left the list for that would take the part that
 * reads it with it, and ask again.
 */
export function useOwnerOffer(context: SettingsContext, access: { status: 'loading' | 'none' | 'unknown' | 'available' }): Offer {
  const answered = useRef<Offer | undefined>(undefined)
  const offer = offerOf(context, access)
  if (offer !== 'loading') answered.current = offer
  return offer === 'loading' ? (answered.current ?? 'loading') : offer
}

/** The way to read again what failed for this row: the reads of the named kinds (the first word of their key) that are in error, and no other. */
export function useReadAgain(kinds: readonly string[]): () => void {
  const queryClient = useQueryClient()
  return () => void queryClient.refetchQueries({ predicate: (query) => query.state.status === 'error' && kinds.includes(String(query.queryKey[0])) })
}
