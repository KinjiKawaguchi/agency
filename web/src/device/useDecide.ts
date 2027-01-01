import { useQueryClient } from '@tanstack/react-query'
import { useCallback } from 'react'
import { useApi } from '../api/context'
import type { DecisionAnswer, DecisionResult, Envelope, Signed } from '../api/clientApi'
import { devicesQuery, meQuery } from '../api/queries'
import { rememberSent } from '@/entities/outbox'
import { buildEnvelope, newEnvelopeId, signEnvelope } from './envelope'
import { deviceIdIn } from './enrollment'
import { CannotSignError } from './signingState'
import { useSettledDeviceKey } from './useDeviceKey'

export { CannotSignError, useDeviceCustody, useHasAskedToBeAdded, useSigningState, type SigningState } from './signingState'

/** How long a list of devices is trusted before a decision asks the node again. */
const DEVICES_FRESH_MS = 5_000

/** A decision signed by this device and ready to send: the envelope, and the notes the node keeps in its log with it. */
export interface SignedDecision {
  envelope: Signed<Envelope>
  title: string
  choiceLabel?: string
}

/** What a caller looks at last, before its decision is signed. Both throw where it may not be. */
export interface LastCheck {
  /** Reads what the decision is about once more. */
  read: () => Promise<void>
  /** Whom the decision is signed for. It is asked as the envelope is built, with nothing to wait for in between, so that no other account can come onto the page after it. */
  account: () => string
}

/**
 * Signs a decision with this device's key, and does not send it: the only kind of decision the node takes is one signed by a
 * device of the org. A device that has no key, or is not added to the team's org, cannot decide; it says why, and the caller keeps
 * the draft. The envelope is made once, with its id, so that sending it again is the same decision.
 */
export function useSignDecision(): (answer: DecisionAnswer, check?: LastCheck) => Promise<SignedDecision> {
  const api = useApi()
  const queryClient = useQueryClient()
  const settledKey = useSettledDeviceKey()
  return useCallback(
    async (answer, check) => {
      const held = await settledKey()
      if (held.status !== 'ready') throw new CannotSignError('unsupported')
      const devices = await queryClient.fetchQuery({ ...devicesQuery(api), staleTime: DEVICES_FRESH_MS })
      const deviceId = deviceIdIn(devices, held.key.publicKey, answer.org)
      if (deviceId === undefined) throw new CannotSignError('not-added')
      const me = await queryClient.fetchQuery({ ...meQuery(api), staleTime: DEVICES_FRESH_MS })
      await check?.read()
      const envelope = buildEnvelope({ answer, account: check === undefined ? me.account.id : check.account(), id: newEnvelopeId(), at: new Date() })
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
