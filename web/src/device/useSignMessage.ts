import { useQueryClient } from '@tanstack/react-query'
import { useCallback } from 'react'
import { useApi } from '../api/context'
import type { Message, Signed } from '../api/clientApi'
import { devicesQuery, meQuery } from '../api/queries'
import { deviceIdIn } from './enrollment'
import { buildMessage, newMessageId, signMessage } from './message'
import { CannotSignError, SignatureFailedError } from './signingState'
import { useSettledDeviceKey } from './useDeviceKey'

/** How long a list of devices is trusted before a message asks the node again. */
const DEVICES_FRESH_MS = 5_000

/** What a message to an agent is made of: where it goes, the words (trimmed and checked), and the reply it answers. */
export interface MessageToSign {
  org: string
  team: string
  /** The agent's `talkWith`, as the node gave it. */
  to: string
  text: string
  inReplyTo?: string
}

/**
 * Signs a message with this device's key under the message kind, and does not send it: the one kind of message the node takes is one signed by a device of the org.
 * A device that has no key, or is not added to the team's org, cannot write; it says why, and the caller keeps the words. The message is made once, with its id,
 * so that sending it again is the same message (and one that is old is written again, signed again, with a new id).
 */
export function useSignMessage(): (message: MessageToSign) => Promise<Signed<Message>> {
  const api = useApi()
  const queryClient = useQueryClient()
  const settledKey = useSettledDeviceKey()
  return useCallback(
    async ({ org, team, to, text, inReplyTo }) => {
      const held = await settledKey()
      if (held.status !== 'ready') throw new CannotSignError('unsupported')
      const devices = await queryClient.fetchQuery({ ...devicesQuery(api), staleTime: DEVICES_FRESH_MS })
      const deviceId = deviceIdIn(devices, held.key.publicKey, org)
      if (deviceId === undefined) throw new CannotSignError('not-added')
      const me = await queryClient.fetchQuery({ ...meQuery(api), staleTime: DEVICES_FRESH_MS })
      const message = buildMessage({ org, team, to, text, ...(inReplyTo === undefined ? {} : { inReplyTo }), account: me.account.id, id: newMessageId(), at: new Date() })
      return signMessage(held.key, deviceId, message).catch((cause: unknown) => {
        throw new SignatureFailedError(cause)
      })
    },
    [api, queryClient, settledKey],
  )
}
