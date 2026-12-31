import type { RequestHold, RequestInTalk, TeamSnapshot } from '../../api/clientApi.ts'
import { failure, json, type FeatureContext, type MockFeature } from './feature.ts'

/** The requests a person puts off, and the ones they are in talk about, as the node lists them apart (docs/protocol.md, "Holding a request" and "Requests in talk"). */
export interface RequestHoldsOptions {
  /** A node with both capabilities: `requestHolds` and `requestTalk`. */
  requestHolds?: boolean
  /** The requests that are held from the start, by their id. */
  held?: Readonly<Record<string, RequestHold>>
  /** The requests the viewer is in talk about, by their id. */
  inTalk?: Readonly<Record<string, RequestInTalk>>
  /** The requests whose proposal changed after the viewer put them off or commented on them. */
  changed?: readonly string[]
  /** Refuses each new hold with these words, as a node does for a request that was answered meanwhile. */
  refuseHoldsWith?: string
}

export interface RequestHoldsApi {
  /** What the node holds, by request. */
  heldRequests: () => Readonly<Record<string, RequestHold>>
  /** How far each thread was marked as seen, in the order the marks came. */
  seenThreads: () => ReadonlyArray<{ request: string; upTo: string }>
  /** Takes a comment on a request with options, which ends its hold: whether the node lists the request in talk from then on, as one with both capabilities does. `hasThread` is false while the comment waits for the team's own node, whose thread says so. */
  commented: (id: string, hasThread: boolean) => boolean
  /** The answer to a read of a team, with what the call asked for apart. */
  listedApart: (snapshot: TeamSnapshot, url: URL) => TeamSnapshot
}

const ONE = /^\/api\/orgs\/([^/]+)\/teams\/([^/]+)\/requests\/([^/]+)\/(hold|seen)$/
/** The most days ahead a hold may end. */
const MOST_DAYS = 366

const without = <Value>(from: Readonly<Record<string, Value>>, id: string): Record<string, Value> => Object.fromEntries(Object.entries(from).filter(([key]) => key !== id))
const within = <Value>(from: Readonly<Record<string, Value>>, ids: readonly string[]): Record<string, Value> => Object.fromEntries(Object.entries(from).filter(([key]) => ids.includes(key)))

export const requestHoldsFeature: MockFeature<RequestHoldsOptions, { requestHolds?: boolean }, RequestHoldsApi> = {
  capability: 'requestHolds',
  select: (options) => {
    let held: Readonly<Record<string, RequestHold>> = options.held ?? {}
    let inTalk: Readonly<Record<string, RequestInTalk>> = options.inTalk ?? {}
    let seen: ReadonlyArray<{ request: string; upTo: string }> = []
    const hold = (id: string, body: unknown, { now }: FeatureContext): Response => {
      if (options.refuseHoldsWith !== undefined) return failure(409, options.refuseHoldsWith)
      const { until } = (body ?? {}) as { until?: unknown }
      const ends = typeof until === 'string' ? Date.parse(until) - now.getTime() : undefined
      if (until !== undefined && (ends === undefined || !(ends > 0) || ends > MOST_DAYS * 24 * 60 * 60 * 1000)) return failure(400, 'until is a time to come, at most 366 days ahead')
      const kept: RequestHold = { at: now.toISOString(), ...(typeof until === 'string' ? { until } : {}) }
      held = { ...held, [id]: kept }
      return json(kept)
    }
    return {
      answer:
        options.requestHolds !== true
          ? undefined
          : async (request, url, context) => {
              const [, org = '', team = '', encoded = '', action] = ONE.exec(url.pathname) ?? []
              if (action === undefined) return undefined
              const id = decodeURIComponent(encoded)
              const view = context.teamView(org, team)
              if (view instanceof Response) return view
              const write = await context.readWrite(request)
              if (write instanceof Response) return write
              if (!view.requests.some((one) => one.id === id)) return failure(404, 'No such request waits for you.')
              if (action === 'hold' && request.method === 'POST') return hold(id, write.body, context)
              if (action === 'hold' && request.method === 'DELETE') {
                held = without(held, id)
                return json({})
              }
              if (action !== 'seen' || request.method !== 'POST') return undefined
              const talk = inTalk[id]
              if (talk === undefined) return failure(404, 'You are not in talk about such a request.')
              seen = [...seen, { request: id, upTo: (write.body as { upTo: string }).upTo }]
              inTalk = { ...inTalk, [id]: { ...talk, isUnread: false } }
              return json({})
            },
      api: {
        heldRequests: () => held,
        seenThreads: () => seen,
        commented: (id, hasThread) => {
          if (options.requestHolds !== true) return false
          held = without(held, id)
          if (hasThread) inTalk = { ...inTalk, [id]: { isUnread: false } }
          return true
        },
        listedApart: (snapshot, url) => {
          const heldHere = url.searchParams.get('holds') === 'apart' ? within(held, snapshot.mine) : {}
          const talkHere = url.searchParams.get('talk') === 'apart' ? within(inTalk, snapshot.mine.filter((id) => heldHere[id] === undefined)) : {}
          const mine = snapshot.mine.filter((id) => heldHere[id] === undefined && talkHere[id] === undefined)
          const changed = url.searchParams.get('holds') === 'apart' ? mine.filter((id) => options.changed?.includes(id)) : []
          return {
            ...snapshot,
            mine,
            ...(changed.length === 0 ? {} : { changed }),
            ...(Object.keys(heldHere).length === 0 ? {} : { held: heldHere }),
            ...(Object.keys(talkHere).length === 0 ? {} : { inTalk: talkHere }),
          }
        },
      },
    }
  },
  // A guest puts off what waits for them, as the owner does.
  isOwnerRoute: () => false,
  fromQuery: (query) => (query?.get('requestHolds') === '1' ? { requestHolds: true } : {}),
  toQuery: (asked) => (asked.requestHolds === true ? [['requestHolds', '1']] : []),
}
