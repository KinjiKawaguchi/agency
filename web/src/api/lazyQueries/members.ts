// The queries of a page that loads on demand, with the calls they make: both are fetched with the page, not with the script every page loads. A call added to such a page is added here, and the first script does not grow.
import { queryOptions } from '@tanstack/react-query'
import { membersCalls } from '../calls/members'
import type { ApiClient } from '../client'
import { POLL_MS } from '../queries'

/** An org's members, devices, open seats and what waits for the root key: the owner's. */
export const membersQuery = (api: ApiClient, org: string) => queryOptions({ queryKey: ['members', org], queryFn: () => api.calls(membersCalls).orgMembers(org), staleTime: 2 * POLL_MS })
