import { useQueryClient } from '@tanstack/react-query'
import { useCallback, useState } from 'react'
import { heldApprovalCalls } from '../../api/calls/heldApprovals'
import type { Custody } from '../../api/clientApi'
import { useApi } from '../../api/context'
import { devicesQuery } from '../../api/queries'
import type { DeviceKey } from '../../device/deviceKey'
import { custodyIn, deviceIdIn } from '../../device/enrollment'
import { useSettledDeviceKey } from '../../device/useDeviceKey'
import { heldApprovalOf, newOnce, signHeldApproval } from './heldApproval'
import { canApproveWith } from './offer'
import type { HeldTerms } from '../../api/heldTerms'

/** Where approving one held change from this browser stands. Trying again after a failure reads the terms again: the version they follow may have moved. */
export type ApprovalStep =
  | { step: 'idle' }
  | { step: 'reading' }
  | { step: 'confirm'; terms: HeldTerms }
  | { step: 'sending'; terms: HeldTerms }
  | { step: 'needsHardware' }
  | { step: 'signed'; org: string; version: number }
  /** `isSent`: the approval had been sent, so where no refusal answered it, it may have arrived. */
  | { step: 'failed'; error: unknown; isSent: boolean }

/** This browser's device in the change's org, as the node lists it now, with the key that signs. */
interface OwnDevice {
  id: string
  custody: Custody
  key: DeviceKey
}

/** This browser cannot sign the approval: its key could not be read, or the change's org does not list it. Nothing was sent. */
export class CannotApproveError extends Error {
  constructor() {
    super('This browser cannot sign the approval.')
    this.name = 'CannotApproveError'
  }
}

/**
 * Approving a held change: read what the root's node holds of it, show it, and only once the owner confirms, sign the approval of exactly what was shown and send it.
 * The custody the node says the change needs is checked against this browser's own before the sheet opens, and again before it signs, with the list of devices read again.
 */
export function useHeldApproval(org: string, id: string): { state: ApprovalStep; start: () => void; confirm: () => void; cancel: () => void } {
  const api = useApi()
  const queryClient = useQueryClient()
  const settledKey = useSettledDeviceKey()
  const [state, setState] = useState<ApprovalStep>({ step: 'idle' })

  /** This browser's device in the org, read afresh: its id and its custody, or nothing when it has no key or is not listed. */
  const ownDevice = useCallback(async (): Promise<OwnDevice | undefined> => {
    const held = await settledKey()
    if (held.status !== 'ready') return undefined
    const devices = await queryClient.fetchQuery({ ...devicesQuery(api), staleTime: 0 })
    const [deviceId, custody] = [deviceIdIn(devices, held.key.publicKey, org), custodyIn(devices, held.key.publicKey, org)]
    return deviceId === undefined || custody === undefined ? undefined : { id: deviceId, custody, key: held.key }
  }, [api, org, queryClient, settledKey])

  const start = useCallback(() => {
    setState({ step: 'reading' })
    void (async () => {
      try {
        const terms = await api.calls(heldApprovalCalls).heldApprovalTerms(org, id)
        const device = await ownDevice()
        if (device === undefined) throw new CannotApproveError()
        setState(canApproveWith(device.custody, terms.custody) ? { step: 'confirm', terms } : { step: 'needsHardware' })
      } catch (error) {
        setState({ step: 'failed', error, isSent: false })
      }
    })()
  }, [api, id, org, ownDevice])

  const confirm = useCallback(() => {
    if (state.step !== 'confirm') return
    const { terms } = state
    setState({ step: 'sending', terms })
    void (async () => {
      let isSent = false
      try {
        const device = await ownDevice()
        if (device === undefined) throw new CannotApproveError()
        if (!canApproveWith(device.custody, terms.custody)) return setState({ step: 'needsHardware' })
        const approval = await signHeldApproval(device.key, await heldApprovalOf(terms, device.id, new Date(), newOnce()))
        isSent = true
        const signed = await api.calls(heldApprovalCalls).approveHeld(terms.org, terms.change.id, approval)
        setState({ step: 'signed', org: signed.org, version: signed.version })
      } catch (error) {
        setState({ step: 'failed', error, isSent })
      }
    })()
  }, [api, ownDevice, state])

  const cancel = useCallback(() => setState({ step: 'idle' }), [])
  return { state, start, confirm, cancel }
}
