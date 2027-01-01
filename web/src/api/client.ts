import { labelsMadePrintable } from '../shared/printable'
import { featureCalls, type FeatureCalls } from './calls'
import { TELEMETRY_ROUTE } from './calls/telemetry'
import { checked, type Transport } from './calls/transport'
import type { About, DecisionEntry, DecisionLog, DecisionResult, Me, OrgDefinition, SignedDecisionInput, TeamSnapshot } from './clientApi'
import { ApiError } from './errors'
import { MalformedAnswer } from './malformedAnswer'
import { readAbout, readMe } from './meAnswers'
import { readDecisionEntry, readDecisionLog } from './decisionsAnswers'
import { readSession } from './sessionAnswers'
import { readTeamSnapshot } from './teamSnapshotAnswers'
import { statusOf, wholeMs, type Sample } from './samples'
import { parseAnswer } from './wellFormed'
import { at, type Target } from './routes'
import { looksLikeExpiredSignIn, SignInExpiredError } from './session'

export type FetchLike = (input: Request) => Promise<Response>

export { ApiError }

/** What the client needs to know about the page it runs in. */
export interface PageEnvironment {
  hostname: () => string
  isOnline: () => boolean
}

const browserPage: PageEnvironment = { hostname: () => window.location.hostname, isOnline: () => navigator.onLine }

export type SessionState = 'ok' | 'expired'

/** The calls every client has: the sign-in, who the viewer is, the node, and the decisions. The other calls are each feature's (`calls/`). */
export interface CoreCalls {
  /** Tells when calls start failing because the sign-in expired, and when one works again. Returns the way to stop. */
  onSession: (listener: (state: SessionState) => void) => () => void
  me: () => Promise<Me>
  /** What the node says about itself: the capabilities a client checks before it relies on something newer than the first release. */
  about: () => Promise<About>
  teamSnapshot: (org: string, team: string, isApart?: boolean, signal?: AbortSignal) => Promise<TeamSnapshot>
  orgDefinition: (org: string) => Promise<OrgDefinition>
  /** The account's recent decisions, newest first. */
  decisions: (limit: number) => Promise<DecisionLog>
  /** One decision of the account, with the request it answered as the node read it then. */
  decision: (id: string) => Promise<DecisionEntry>
  /** Sends a decision already signed by one of this account's devices. */
  decideSigned: (org: string, team: string, input: SignedDecisionInput) => Promise<DecisionResult>
}

type ClientCalls = CoreCalls & FeatureCalls

export type ApiClient = ClientCalls & {
  /**
   * Binds the calls of a page that loads on demand to this client's sign-in, token and timing: the page imports the module of its calls, so they are fetched with it and not with the script
   * every page loads. A call of such a module that throws before it asks fails as a call fails, with a rejected promise.
   */
  calls: <T>(feature: (transport: Transport) => T) => T
}

/** The client's own calls and the features' share no name: one that did would be replaced by the other without a word, and a call that signs a decision is not to be. A name in both stops the compile here. */
const callsDoNotOverlap: [keyof CoreCalls & keyof FeatureCalls] extends [never] ? true : never = true
void callsDoNotOverlap


/** The longest title or option label the node keeps in its decision log. */
const MAX_LOGGED_TEXT = 200

/**
 * Trimmed, and when longer than the node keeps, cut so that the text and its ellipsis fit. The node
 * counts Unicode scalar values, as Rust `chars` does, so the count is by code point, not UTF-16 unit.
 */
export function forLog(text: string): string {
  const characters = [...text.trim()]
  if (characters.length <= MAX_LOGGED_TEXT) return characters.join('')
  return `${characters.slice(0, MAX_LOGGED_TEXT - 1).join('').trimEnd()}…`
}

/** What the node says when a write's token is not the one it holds. */
/** What the node's 403 says when the write token is missing or wrong (it starts again with a new one), as against a refusal of the viewer. */
export const STALE_TOKEN = 'write token'

/** What the node's 401 says for a sign-in made with a key the provider does not publish (docs/protocol.md, "Who is let in"); it dropped the Access cookie with it, so signing in again makes one it can check. */
export const SIGN_IN_AGAIN = 'sign in again: this sign-in was made with a key the provider does not publish'

/** Whether an answer is the node's request to sign in again. */
async function asksToSignInAgain(response: Response): Promise<boolean> {
  if (response.status !== 401) return false
  const body: unknown = await response.clone().json().catch(() => undefined)
  return typeof body === 'object' && body !== null && (body as { error?: unknown }).error === SIGN_IN_AGAIN
}

/** The node puts a token for this page in its served index.html; every write sends it back. */
function readToken(): string {
  return document.querySelector('meta[name="agency-token"]')?.getAttribute('content') ?? '' /* stand-in-ok(device): the write token the node put in this page, not a value the node answers with */
}

/** The statuses whose answer may carry a code (docs/protocol.md, "Refusals"). A 401 is read before this, as a sign-in to make again or as a signature. */
const CODED_STATUSES: readonly number[] = [400, 403, 404, 409]

/** What a call is answered with. A read's answer is refused when a name or a text in it holds a lone surrogate (a 503, as an answer that is not what the route promises is). */
async function readJson<T>(response: Response, isRead = false): Promise<T> {
  // Stryker disable next-line all: whatever stands for a body that cannot be read is no JSON, which `parseAnswer` takes as `{}`
  const text = await response.text().catch(() => '')
  let body: unknown
  try {
    body = parseAnswer(text, isRead && response.ok)
  } catch (error) {
    throw error instanceof MalformedAnswer ? new ApiError(error.message, 503) : error
  }
  if (!response.ok) {
    const message = typeof body === 'object' && body !== null && 'error' in body ? String(body.error) : `HTTP ${response.status}`
    const waited = Number(response.headers.get('retry-after'))
    const signOut = typeof body === 'object' && body !== null && 'signOut' in body && typeof body.signOut === 'string' ? body.signOut : undefined
    // On any other status the field is not protocol and is not read.
    const code = CODED_STATUSES.includes(response.status) && typeof body === 'object' && body !== null && 'code' in body && typeof body.code === 'string' ? body.code : undefined
    throw new ApiError(message, response.status, Number.isInteger(waited) && waited >= 0 && response.headers.get('retry-after') !== null ? waited : undefined, signOut, code)
  }
  // The labels in an answer are drawn as they are printed on a terminal: a hidden character is a `?`.
  return labelsMadePrintable(body) as T
}

/** How long after a call failed without an answer the node is asked whether the sign-in is really gone. */
const CONFIRM_AFTER_MS = 1000

export interface ClientOptions {
  /** For tests: the wait before the node is asked whether the sign-in is gone. */
  confirmAfterMs?: number
  /** Told how long each call took (its route template, how it ended, the milliseconds until its body was read), for the page's report to the node. */
  onSample?: (sample: Sample) => void
  /** For tests: the clock the calls are timed by, in milliseconds. */
  clock?: () => number
}

/** What a call that ended with an error comes to in a report: its class, `network` for no answer, and nothing for one that says nothing of the node (the page cancelled it, or the sign-in is gone). */
function endOf(error: unknown, request: Request): Sample['status'] | undefined {
  if (error instanceof ApiError) return statusOf(error.status)
  if (error instanceof SignInExpiredError || wasCancelled(error, request)) return undefined
  return 'network'
}

/** A redirect that was not followed: what a browser answers for one with `redirect: 'manual'`, or, from a stand-in for the browser, a 3xx. */
const isRedirected = (answer: Response): boolean => answer.type === 'opaqueredirect' || (answer.status >= 300 && answer.status < 400)

/** A call the page cancelled itself (a screen closed, a read replaced by another): it says nothing about the sign-in. */
const wasCancelled = (cause: unknown, request: Request): boolean => request.signal.aborted || (cause instanceof DOMException && cause.name === 'AbortError')

/** The page the node serves now, asked anew past what the browser keeps. It is no answer of the client API and holds no label; its one reader is shared/lib/loading/servedBuild.ts. */
export const fetchServedPage = (signal: AbortSignal): Promise<Response> => fetch('/', { cache: 'no-store', credentials: 'same-origin', redirect: 'error', signal, headers: { accept: 'text/html' } })

/** A built file of the page, asked for as plain bytes. It is no answer of the client API and holds no label; its one reader is shared/lib/loading/neededFiles.ts. */
export const fetchBuiltFile = (path: string): Promise<Response> => fetch(path, { credentials: 'same-origin', redirect: 'error' })

/** Talks to the home node. `send` is injectable so tests can route calls to the mock node. */
export function createApiClient(send: FetchLike = (request) => fetch(request), page: PageEnvironment = browserPage, { confirmAfterMs = CONFIRM_AFTER_MS, onSample, clock = () => performance.now() }: ClientOptions = {}): ApiClient {
  const url = (path: string): URL => new URL(path, window.location.origin)
  const listeners = new Set<(state: SessionState) => void>()
  const tell = (state: SessionState): void => listeners.forEach((listener) => listener(state))

  /**
   * Whether the sign-in is really gone: asked a moment after a call failed without an answer, with one call to
   * the node that takes no part in anything else, and that does not follow a redirect. Access's redirect to its
   * login then comes back as what it is (an `opaqueredirect`), which is the one sign of an expired sign-in; a
   * failure of the connection stays a network error, and any other answer means the sign-in holds. Calls that
   * failed at the same moment share the one asking.
   */
  let confirming: Promise<boolean> | undefined
  const isSignInGone = (): Promise<boolean> => {
    confirming ??= (async () => {
      await new Promise((resolve) => setTimeout(resolve, confirmAfterMs))
      if (!looksLikeExpiredSignIn({ hostname: page.hostname() }, page.isOnline())) return false
      return send(new Request(url('/api/session'), { headers: { accept: 'application/json' }, redirect: 'manual' })).then(isRedirected, () => false)
    })().finally(() => {
      confirming = undefined
    })
    return confirming
  }

  /**
   * Sends a call. One that fails without an answer, away from this machine, may be the redirect Access makes once the
   * sign-in expired, but a lost connection fails the same way, as does a call the page cancelled. It is taken for an
   * expired sign-in only when the node, asked a moment later, answers nothing either; otherwise it fails as it did.
   */
  const dispatch = async (request: Request): Promise<Response> => {
    let response: Response
    try {
      response = await send(request)
    } catch (cause) {
      if (wasCancelled(cause, request) || !looksLikeExpiredSignIn({ hostname: page.hostname() }, page.isOnline()) || !(await isSignInGone())) throw cause
      tell('expired')
      throw new SignInExpiredError()
    }
    if (await asksToSignInAgain(response)) {
      tell('expired')
      throw new SignInExpiredError()
    }
    tell('ok')
    return response
  }
  /** Runs a call and tells how long it took until its body was read, and how it ended; the call that carries the report itself is not told. */
  const measured = async <T>(target: Target, request: Request, run: () => Promise<T>): Promise<T> => {
    if (onSample === undefined || target.route === TELEMETRY_ROUTE) return run()
    const started = clock()
    try {
      const result = await run()
      onSample({ route: target.route, status: '2xx', ms: wholeMs(clock() - started) })
      return result
    } catch (error) {
      const status = endOf(error, request)
      if (status !== undefined) onSample({ route: target.route, status, ms: wholeMs(clock() - started) })
      throw error
    }
  }
  const fetchAnswer = <T>(target: Target<`GET ${string}`>, accept: string, read: (response: Response) => Promise<T>, signal?: AbortSignal): Promise<T> => {
    // Stryker disable next-line ConditionalExpression: a request made with `signal: undefined` is the one made with none
    const request = new Request(url(target.path), { headers: { accept }, ...(signal === undefined ? {} : { signal }) })
    return measured(target, request, () => dispatch(request).then(read))
  }
  /** A file as the node gave it, byte for byte: it is not read as JSON, so no character of it is changed. A refusal is read as any answer's. */
  const readBytes = (response: Response): Promise<ArrayBuffer> => (response.ok ? response.arrayBuffer() : readJson<never>(response))
  // Stryker disable next-line StringLiteral: any `as` but 'bytes' is a read of JSON, so the default is only a name
  const get = <T>(target: Target<`GET ${string}`>, signal?: AbortSignal, as: 'json' | 'bytes' = 'json'): Promise<T> =>
    as === 'bytes' ? (fetchAnswer(target, 'application/octet-stream', readBytes, signal) as Promise<T>) : fetchAnswer(target, 'application/json', (response) => readJson<T>(response, true), signal)
  /** The page's token goes stale when the node starts again: a token read from `/api/session` after that is kept for the writes that follow. */
  let renewedToken: string | undefined

  const write = <T>(method: 'POST' | 'PUT' | 'DELETE', target: Target, body: unknown, token: string, keepalive = false): Promise<T> => {
    const request = new Request(url(target.path), { method, headers: { ...(body === undefined ? {} : { 'content-type': 'application/json' }), 'x-agency-token': token }, ...(body === undefined ? {} : { body: JSON.stringify(body) }), ...(keepalive ? { keepalive: true } : {}) })
    return measured(target, request, () => dispatch(request).then(readJson<T>))
  }

  /**
   * A write: JSON with the page's token, which the node demands of every write. The token changes each time the node
   * starts, so a page that was open across a start gets 403 "missing or wrong write token": it asks the node for the
   * token once, and sends the write again once (docs/protocol.md, `/api/session`). A second refusal, or any other, is the answer.
   */
  const submit = async <T>(method: 'POST' | 'PUT' | 'DELETE', target: Target, body: unknown, keepalive = false): Promise<T> => {
    try {
      return await write<T>(method, target, body, renewedToken ?? readToken(), keepalive)
    } catch (error) {
      if (!(error instanceof ApiError) || error.status !== 403 || !error.message.includes(STALE_TOKEN)) throw error
      renewedToken = checked(readSession)(await get<unknown>(at('GET /api/session'))).writeToken
      return write<T>(method, target, body, renewedToken, keepalive)
    }
  }
  const post = <T>(target: Target<`POST ${string}`>, body: unknown, keepalive = false): Promise<T> => submit<T>('POST', target, body, keepalive)
  const put = <T>(target: Target<`PUT ${string}`>, body: unknown): Promise<T> => submit<T>('PUT', target, body)
  /** A DELETE has the write token and no body. */
  const remove = (target: Target<`DELETE ${string}`>): Promise<unknown> => submit<unknown>('DELETE', target, undefined)

  const transport: Transport = { get, post, put, remove }
  return { ...failingAsCalls<ClientCalls>({
    // The features first: a call of the client's own (the sign-in, the decisions) is never replaced by a feature's of the same name.
    ...featureCalls(transport),
    onSession: (listener) => {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
    me: async () => checked(readMe)(await get<unknown>(at('GET /api/me'))),
    about: async () => checked(readAbout)(await get<unknown>(at('GET /api/about'))),
    teamSnapshot: async (org, team, isApart = false, signal) => checked(readTeamSnapshot)(await get<unknown>(at('GET /api/orgs/{org}/teams/{team}/view', { org, team }, isApart ? { holds: 'apart', talk: 'apart' } : {}), signal)),
    // Read by the evaluation and by a project's aim, not by every page: the reader is fetched with them.
    orgDefinition: async (org) => checked((await import('./orgDefinitionAnswers')).readOrgDefinition)(await get<unknown>(at('GET /api/orgs/{org}', { org }))),
    decisions: async (limit) => checked(readDecisionLog)(await get<unknown>(at('GET /api/decisions', {}, { limit }))),
    decision: async (id) => checked(readDecisionEntry)(await get<unknown>(at('GET /api/decisions/{id}', { id }))),
    decideSigned: (org, team, { envelope, title, choiceLabel }) => {
      // The label travels only with a choice, and both notes are trimmed and cut for the log.
      const label = envelope.body.payload.choice === undefined || choiceLabel === undefined || forLog(choiceLabel) === '' ? {} : { choiceLabel: forLog(choiceLabel) }
      const input: SignedDecisionInput = { envelope, ...(title === undefined ? {} : { title: forLog(title) }), ...label }
      return post<DecisionResult>(at('POST /api/orgs/{org}/teams/{team}/envelopes', { org, team }), input)
    },
  }), calls: (feature) => failingAsCalls(feature(transport)) }
}

/**
 * Calls with each one that throws before it asks (a route `at` refuses, such as one with a `..` from a node's answer) failing as a call fails, with a rejected promise, so that
 * a caller that waits for it or catches it sees the failure, never an exception thrown at it. What is not an object of calls (a read made at once, a promise) is left as it is.
 */
function failingAsCalls<T>(calls: T): T {
  if (typeof calls !== 'object' || calls === null || calls instanceof Promise) return calls
  const wrapped = Object.entries(calls).map(([name, call]) => [
    name,
    (...args: unknown[]): unknown => {
      try {
        return (call as (...given: unknown[]) => unknown)(...args)
      } catch (error) {
        return Promise.reject(error instanceof Error ? error : new Error(String(error)))
      }
    },
  ])
  return Object.fromEntries(wrapped) as T
}
