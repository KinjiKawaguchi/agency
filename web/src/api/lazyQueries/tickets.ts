// The queries of a page that loads on demand, with the calls they make: both are fetched with the page, not with the script every page loads. A call added to such a page is added here, and the first script does not grow.
import { queryOptions } from '@tanstack/react-query'
import { ticketsCalls } from '../calls/tickets'
import type { ApiClient } from '../client'
import { TICKETS_KEY } from '../queries'

/** The owner's tickets of an org: every team's epics and tickets. The node keeps each team's answer for a minute, so a read more often asks nothing new. */
export const ticketsQuery = (api: ApiClient, org: string) => queryOptions({ queryKey: [...TICKETS_KEY, org], queryFn: () => api.calls(ticketsCalls).orgTickets(org), staleTime: 60_000 })
