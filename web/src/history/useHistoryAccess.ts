import { useOwnerAccess, type OwnerAccess } from '../reading/useOwnerAccess'
import { historyCalls } from '../api/calls/history'

/**
 * Whether this viewer is the owner whose org's history this is, and the node says it has one: the node lists the `history` capability when it serves it, and the owner's read is
 * the test. See `useOwnerAccess` for the states.
 */
export type HistoryAccess = OwnerAccess

export function useHistoryAccess(): HistoryAccess {
  // One entry of each org is the owner's test: the history itself is read by the screen, every page of it, so that this does not ask for the whole first page of every org.
  return useOwnerAccess('history', (api, org) => ({ queryKey: ['history-access', org], queryFn: () => api.calls(historyCalls).orgHistory(org, { limit: 1 }), staleTime: 60_000 }))
}
