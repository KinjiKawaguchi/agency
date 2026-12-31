import { queryOptions } from '@tanstack/react-query'
import { permissionsCalls, type Subject } from '../calls/orgPermissions'
import type { ApiClient } from '../client'
import { POLL_MS } from '../queries'

/** One displayed member, one chart version, one visit. Never reuse an earlier visit's answer. */
export const permissionsQuery = (api: ApiClient, subject: Subject, visit: string) =>
  queryOptions({
    queryKey: ['org-permissions', subject.org, subject.kind, subject.id, subject.version, visit],
    queryFn: ({ signal }) => api.calls(permissionsCalls).permissions(subject, signal),
    gcTime: 0,
    retry: false,
    refetchInterval: (query) => query.state.status === 'error' ? false : POLL_MS,
  })
