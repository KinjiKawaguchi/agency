import { ApiError } from '../../api/errors'
import { createApiClient, type ApiClient } from '../../api/client'
import { UnsafeSegment } from '../../api/routes'
import { SignInExpiredError } from '../../api/session'
import { createTestNode } from '../testDevice'
import type { Body } from './mutations'
import type { Surface } from './surfaces'

/** A node that has every feature the screens read, so that every path but the one under test answers with a good answer. */
export const FULL_NODE = { chart: 'sample', tickets: true, members: true, claims: 'waiting', outcomes: true, unitReadings: true, usage: true, activity: true, evaluation: true, budget: true, conversations: true, history: 5, convergence: true, metrics: 'usual', plugins: 'sample', timelines: true } as const

/** The statuses a node may answer a read with, that a `Response` takes: the first is what a node that is well says. */
export const STATUSES = [200, 200, 200, 200, 201, 299, 300, 301, 400, 401, 403, 404, 409, 413, 422, 429, 500, 502, 503, 504, 599]

/**
 * The errors a call may end with: an answer the node gave with an error status (an answer that is not what the route promises is one: a 503, `checked` in `api/calls/transport.ts`), a sign-in that ended, a name that
 * cannot be asked for. A `MalformedAnswer` that got out of the client is not one: the reader that threw it was not asked through `checked`.
 */
export const isNamedError = (failure: unknown): boolean => failure instanceof ApiError || failure instanceof SignInExpiredError || failure instanceof UnsafeSegment

/** A status that has no body: a `Response` refuses to hold one. */
const hasNoBody = (status: number): boolean => status === 204 || status === 205 || status === 304

/** The client over a transport that answers every path as the mock node does, except the path under test, which gets the bytes. */
export function clientAnswering(surface: Surface, body: Body, status: number): ApiClient {
  const node = createTestNode(FULL_NODE)
  return createApiClient(async (request) => {
    if (new URL(request.url, 'http://mock.local').pathname !== surface.path) return node.handle(request)
    return new Response(hasNoBody(status) ? null : (body as BodyInit), { status, headers: { 'content-type': 'application/json' } })
  })
}

export interface Outcome {
  value: boolean
  /** The named error that refused the bytes, when one did. */
  refusal: Error | undefined
  /** An error that no caller expects: a `TypeError`, a `RangeError`, anything the client does not name. */
  violation: Error | undefined
}

/** What came of the bytes: a value, an error the client names, or a violation. */
export async function attempt(surface: Surface, body: Body, status: number): Promise<Outcome> {
  try {
    await surface.run(clientAnswering(surface, body, status))
    return { value: true, refusal: undefined, violation: undefined }
  } catch (failure) {
    if (isNamedError(failure)) return { value: false, refusal: failure as Error, violation: undefined }
    return { value: false, refusal: undefined, violation: failure instanceof Error ? failure : new Error(String(failure)) }
  }
}
