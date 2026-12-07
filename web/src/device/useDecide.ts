import { useQueryClient } from '@tanstack/react-query'
import { useCallback } from 'react'
import { useApi } from '../api/context'
import type { Custody, DecisionAnswer, DecisionResult, Envelope, Signed } from '../api/clientApi'
import { devicesQuery, meQuery } from '../api/queries'
import { rememberSent } from '../notifications/sent'
import { useRead } from '../reading/useRead'
import { buildEnvelope, newEnvelopeId, signEnvelope } from './envelope'
import { custodyIn, deviceIdIn } from './enrollment'
import { useDeviceKey, useSettledDeviceKey } from './useDeviceKey'

/** How long a list of devices is trusted before a decision asks the node again. */
const DEVICES_FRESH_MS = 5_000

/** This device cannot sign a decision: its browser cannot make keys, or it is not added to the team's org. */
export class CannotSignError extends Error {
  readonly reason: 'unsupported' | 'not-added'

  constructor(reason: 'unsupported' | 'not-added') {
    super(reason === 'unsupported' ? 'This browser cannot make the key that signs decisions.' : 'This device is not added to this organization.')
    this.name = 'CannotSignError'
    this.reason = reason
  }
}

/** A decision signed by this device and ready to send: the envelope, and the notes the node keeps in its log with it. */
export interface SignedDecision {
  envelope: Signed<Envelope>
  title: string
  choiceLabel?: string
}

/**
 * Signs a decision with this device's key, and does not send it: the only kind of decision the node takes is one signed by a
 * device of the org. A device that has no key, or is not added to the team's org, cannot decide; it says why, and the caller keeps
 * the draft. The envelope is made once, with its id, so that sending it again is the same decision.
 */
export function useSignDecision(): (answer: DecisionAnswer) => Promise<SignedDecision> {
  const api = useApi()
  const queryClient = useQueryClient()
  const settledKey = useSettledDeviceKey()
  return useCallback(
    async (answer) => {
      const held = await settledKey()
      if (held.status !== 'ready') throw new CannotSignError('unsupported')
      const devices = await queryClient.fetchQuery({ ...devicesQuery(api), staleTime: DEVICES_FRESH_MS })
      const deviceId = deviceIdIn(devices, held.key.publicKey, answer.org)
      if (deviceId === undefined) throw new CannotSignError('not-added')
      const me = await queryClient.fetchQuery({ ...meQuery(api), staleTime: DEVICES_FRESH_MS })
      const envelope = buildEnvelope({ answer, account: me.account.id, id: newEnvelopeId(), at: new Date() })
      rememberSent(envelope.id)
      return { envelope: await signEnvelope(held.key, deviceId, envelope), title: answer.title, ...(answer.choiceLabel === undefined ? {} : { choiceLabel: answer.choiceLabel }) }
    },
    [api, queryClient, settledKey],
  )
}

/** Signs a decision and sends it, and waits for the node's answer: for a caller that has nothing to do before it. */
export function useDecide(): (answer: DecisionAnswer) => Promise<DecisionResult> {
  const api = useApi()
  const sign = useSignDecision()
  return useCallback(async (answer) => api.decideSigned(answer.org, answer.team, await sign(answer)), [api, sign])
}

/**
 * Whether this device can sign for `org`, as far as is known: `checking` while the key or the node's list is still coming, and `unknown` once the list could not be read,
 * which says nothing of whether the key is added.
 */
export type SigningState = 'checking' | 'unknown' | 'ready' | 'not-added' | 'unsupported'

export function useSigningState(org: string): SigningState {
  const api = useApi()
  const key = useDeviceKey()
  const devices = useRead(devicesQuery(api))
  if (key.status === 'unsupported' || key.status === 'failed') return 'unsupported'
  if (key.status !== 'ready' || devices.status === 'loading') return 'checking'
  if (devices.status !== 'complete') return 'unknown'
  return deviceIdIn(devices.value, key.key.publicKey, org) === undefined ? 'not-added' : 'ready'
}


/** Whether this browser has asked to be added and its request still waits for a device to approve it: what "not added" means for someone who has done what the screen would ask. */
export function useHasAskedToBeAdded(): boolean {
  const api = useApi()
  const key = useDeviceKey()
  const devices = useRead(devicesQuery(api))
  if (key.status !== 'ready' || devices.status !== 'complete') return false
  return devices.value.requests.some((request) => request.publicKey === key.key.publicKey)
}

/** Where this device's key is kept in `org`, as the org lists it; nothing while that is being read or could not be, and for a key the org does not hold. */
export function useDeviceCustody(org: string): Custody | undefined {
  const api = useApi()
  const key = useDeviceKey()
  const devices = useRead(devicesQuery(api))
  if (key.status !== 'ready' || devices.status !== 'complete') return undefined
  return custodyIn(devices.value, key.key.publicKey, org)
}
