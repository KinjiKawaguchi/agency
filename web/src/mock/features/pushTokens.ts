import type { PushToken } from '../../api/clientApi'
import { idOf } from '../webPush.ts'
import { failure, json, type FeatureContext, type MockFeature } from './feature.ts'

/** The iPhones' push tokens (`/api/push/tokens`): a registration, the list the owner reads, and a removal. */
export interface PushTokensOptions {
  /** Makes `POST /api/push/tokens` answer this status, as a node that does not serve it yet (404) or is failing. */
  pushTokensFailWith?: number
  /** (From the push feature.) A node that ties a registration to a device takes `device` only for a current device of the account. */
  pushDevice?: boolean
}

export interface PushTokensApi {
  /** What the node holds, as a test reads the tokens. */
  pushTokens: () => ReadonlyArray<{ token: string; environment: string; label: string }>
  pushTokenEntries: () => ReadonlyArray<PushToken>
}

const PATH = '/api/push/tokens'
const ONE = /^\/api\/push\/tokens\/([^/]+)$/

export const pushTokensFeature: MockFeature<PushTokensOptions, object, PushTokensApi> = {
  select: (options, context) => {
    let entries: ReadonlyArray<PushToken> = []
    // A node that ties registrations to devices drops the ones that name a device that is no longer the account's.
    if (options.pushDevice === true) context.onDeviceRemoved(() => void (entries = entries.filter((one) => one.device === undefined || context.deviceIds().has(one.device))))
    /** The owner's write: the page's token and JSON, a lowercase-hex token, its environment, and a label. Idempotent per token. */
    const register = async (request: Request, given: FeatureContext): Promise<Response> => {
      if (options.pushTokensFailWith !== undefined) return failure(options.pushTokensFailWith, 'The node does not take push tokens.')
      const write = await given.readWrite(request)
      if (write instanceof Response) return write
      const { token, environment, label, device } = (write.body ?? {}) as Record<string, unknown>
      if (typeof token !== 'string' || !/^[0-9a-f]{32,200}$/.test(token)) return failure(400, 'The token is hex of 32 to 200 characters.')
      if (environment !== 'sandbox' && environment !== 'production') return failure(400, 'The environment is sandbox or production.')
      if (typeof label !== 'string' || label.trim() === '') return failure(400, 'The label is missing.')
      // As for a subscription: a node without `pushDevice` refuses a field it does not know, and one with it takes `device` only for a current device.
      if (device !== undefined && (typeof device !== 'string' || options.pushDevice !== true || !given.deviceIds().has(device))) return failure(400, options.pushDevice === true ? 'That is not a device of this account.' : 'Unknown field `device`.')
      entries = [...entries.filter((one) => one.token !== token), { id: idOf(token), token, environment, label, registeredAt: given.now.toISOString(), events: ['request'], ...(typeof device === 'string' ? { device } : {}) }]
      return json({})
    }
    return {
      answer: async (request, url, given) => {
        if (url.pathname === PATH && request.method === 'POST') return register(request, given)
        if (url.pathname === PATH && request.method === 'GET') return json({ tokens: entries.map((one) => ({ ...one, token: one.token.slice(-8) })) })
        const removal = ONE.exec(url.pathname)
        if (removal === null || request.method !== 'DELETE') return undefined
        const write = await given.readWrite(request)
        if (write instanceof Response) return write
        const named = decodeURIComponent(removal[1] ?? '')
        entries = entries.filter((one) => one.id !== named && one.token !== named)
        return new Response(null, { status: 204 })
      },
      api: { pushTokens: () => entries.map(({ token, environment, label }) => ({ token, environment, label })), pushTokenEntries: () => entries },
    }
  },
  // A hosted member has no phone of the owner's: the registration, the list and the removal are the owner's.
  isOwnerRoute: (pathname) => pathname === PATH || ONE.test(pathname),
  fromQuery: () => ({}),
  toQuery: () => [],
}
