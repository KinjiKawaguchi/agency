import { queryOptions } from '@tanstack/react-query'
import type { ApiClient } from '../../../../api/client'
import { checked } from '../../../../api/calls/transport'
import { ApiError } from '../../../../api/errors'
import { POLL_MS } from '../../../../api/queries'
import { at } from '../../../../api/routes'
import { readProjectsProgress } from './projectsProgressAnswers'

/** A 403 (a viewer it is not for) or a 404 (a node or an org that does not have it). */
const isNotReadable = (error: unknown): boolean => error instanceof ApiError && (error.status === 403 || error.status === 404)

/**
 * How far each project of the org moved in the last 24 hours, for the owner. A 403 or 404 is no progress to show (a node that does not serve it, or a viewer
 * it is not for): the tab then draws its projects as it does without it, and stops asking. A read that failed with nothing read is not polled either: a poll
 * would put it back to waiting, with the failure gone from the screen, for the half minute of its retries; the reload button and the window's focus ask again.
 */
export const projectsProgressQuery = (api: ApiClient, org: string) =>
  queryOptions({
    // Stryker disable next-line StringLiteral: the name only keeps this read apart from the others of the app; nothing reads it
    queryKey: ['projects-progress', org],
    queryFn: async () => {
      try {
        const data = await api.calls(({ get }) => get<unknown>(at('GET /api/orgs/{org}/progress/projects', { org }))).then(checked(readProjectsProgress))
        return { status: 'available' as const, data }
      } catch (error) {
        if (isNotReadable(error)) return { status: 'none' as const }
        throw error
      }
    },
    staleTime: (query) => (query.state.data?.status === 'none' ? Infinity : POLL_MS),
    refetchInterval: (query) => (query.state.data?.status === 'none' || (query.state.data === undefined && query.state.status === 'error') ? false : POLL_MS),
  })
