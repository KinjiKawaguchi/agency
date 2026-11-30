import { sampleReadings } from '../../api/outcomesSamples'
import { ORG_DEFINITION } from '../fixtures.ts'
import { createMockOutcomes } from '../outcomes'
import { failure, json, type MockFeature } from './feature.ts'

/** The owner's numbers (`/api/orgs/{org}/outcomes`, its readings and the observations the owner enters): the shared samples and what was entered, over the days asked. */
export interface OutcomesOptions {
  /** The owner is reading: the node serves the outcomes and the readings (the shared samples). Otherwise those routes answer 403, as to anyone but the owner. */
  outcomes?: boolean
  /** Makes the outcomes routes answer this status, as a node that fails (503). */
  outcomesFailWith?: number
  /**
   * What a running node takes with it when it serves the owner's numbers: the samples are of fixed days, and the cost beside them is drawn over the same days,
   * so its day is pinned to them and the evaluation is on. Given by the feature when the running node is asked for it, not by a test.
   */
  now?: Date
  evaluation?: boolean
}

const PATH = /^\/api\/orgs\/([^/]+)\/outcomes(\/readings|\/observations)?$/

export const outcomesFeature: MockFeature<OutcomesOptions, Pick<OutcomesOptions, 'outcomes'>> = {
  // Not a capability of the node: it has none to say, and the routes refuse while the owner is not reading.
  select: (options, context) => {
    // What the owner enters is kept by the node, so it is made once for a node.
    const outcomes = createMockOutcomes(context.now)
    return async (request, url) => {
      const matched = PATH.exec(url.pathname)
      const part = matched?.[2]
      if (matched === null || !(request.method === 'GET' || (request.method === 'POST' && part === '/observations'))) return undefined
      if (options.outcomesFailWith !== undefined) return failure(options.outcomesFailWith, 'The numbers could not be read.')
      if (options.outcomes !== true) return failure(403, 'Only the owner reads these numbers.')
      if ((matched[1] ?? '') !== ORG_DEFINITION.org) return failure(404, 'No such organization.')
      if (part === '/readings') return json(sampleReadings)
      if (part === '/observations') {
        if (request.method === 'POST') {
          const write = await context.readWrite(request)
          if (write instanceof Response) return write
          const entered = outcomes.enter(write.body)
          return outcomes.isRefusal(entered) ? failure(entered.status, entered.message) : json(entered)
        }
        const limit = Number(url.searchParams.get('limit') ?? 100)
        if (!Number.isInteger(limit) || limit < 1 || limit > 500) return failure(400, 'limit must be between 1 and 500.')
        const history = outcomes.history(url.searchParams.get('kpi') ?? '', limit)
        return outcomes.isRefusal(history) ? failure(history.status, history.message) : json(history)
      }
      const days = Number(url.searchParams.get('days') ?? 14)
      if (!Number.isInteger(days) || days < 1 || days > 90) return failure(400, 'days must be between 1 and 90.')
      return json(outcomes.answer(days))
    }
  },
  isOwnerRoute: (pathname) => PATH.test(pathname),
  fromQuery: (_query, resolved) => (resolved.outcomes ? { outcomes: true, now: new Date('2026-11-24T12:00:00Z'), evaluation: true } : {}),
  toQuery: ({ outcomes }) => (outcomes === true ? [['outcomes', '1']] : []),
}
