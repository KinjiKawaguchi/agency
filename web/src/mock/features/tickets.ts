import sample from '../../../../testdata/client/tickets.json' with { type: 'json' }
import { failure, json, type MockFeature } from './feature.ts'

/** The owner's tickets of an org (`GET /api/orgs/{org}/tickets`): what the node answered in its own test, for the org it describes. */
export interface TicketsOptions {
  /** A node that serves the tickets to its owner and lists the `tickets` capability; otherwise the route answers 404. */
  tickets?: boolean
}

const PATH = /^\/api\/orgs\/([^/]+)\/tickets$/

export const ticketsFeature: MockFeature<TicketsOptions, TicketsOptions> = {
  capability: 'tickets',
  select: (options) =>
    options.tickets !== true
      ? undefined
      : (request, url) => {
          const matched = PATH.exec(url.pathname)
          if (matched === null || request.method !== 'GET') return undefined
          return matched[1] === sample.org ? json(sample) : failure(404, 'No such organization.')
        },
  isOwnerRoute: (pathname) => PATH.test(pathname),
  fromQuery: (query) => (query?.get('tickets') === '1' ? { tickets: true } : {}),
  toQuery: ({ tickets }) => (tickets === true ? [['tickets', '1']] : []),
}
