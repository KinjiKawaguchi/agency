import { type QueryClient, useMutation, useQueryClient } from '@tanstack/react-query'
import { useRef } from 'react'
import { isAnswerLost } from '@/api/answerLost'
import { deviceChangeCalls } from '@/api/calls/deviceChanges'
import type { ApiClient } from '@/api/client'
import type { Device } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { allDecisionsQuery, DEVICES_KEY, devicesQuery, meQuery } from '@/api/queries'
import { signChange } from '../../model/signers/changes'
import type { DeviceKey } from '@/device/deviceKey'
import { deviceWriteFailure } from '../../model/signers/deviceWriteFailure'
import { pairingCodeOf } from '@/shared/public-key'
import { queuedCount } from '../../model/signers/queuedCount'
import { isRemovable, removalPlanOf, removeChangeFor, type RemovalPlan } from '../../model/signers/removal'
import { mayHaveBeenWritten, removalOutcomeOf, type RemovalStep } from '../../model/signers/removalOutcome'
import { useReplaceDeviceKey } from '@/device/useDeviceKey'
import { useFailureHere } from '../../model/signers/useFailureHere'
import { useI18n } from '@/i18n'
import { completeOf, useRead } from '@/shared/reading'
import { answerOf } from '../../model/signers/changeAnswer'
import { useToast } from '@/shared/Toasts'
import type { ConfirmDialog } from '@/shared/ui/confirm-dialog'
import { withoutRepeats, type NoteWords } from './Note'
import { QueuedDecisions } from './QueuedDecisions'
import { orgNames } from './orgNames'
import '@/i18n/areas/deviceRemoval'
import '@/i18n/areas/devicesPage'
import '@/i18n/areas/settingsSigners'

const messageOf = (failure: unknown): string => (failure instanceof Error ? failure.message : String(failure))

/** Whether the node's answer says the change went on to the root key's node, which this node learns of only once it has caught up. */
function isDelivered(result: unknown): boolean {
  // Stryker disable next-line OptionalChaining: an answer that is null, read without the `?.`, fails the step as one that did not come back, and the list read again says the same of it (tested both ways)
  return (result as { outcome?: unknown } | null | undefined)?.outcome === 'delivered'
}

/** The orgs whose list, read again from the node, still has the device; none known when the list cannot be read. */
async function listedIn(queryClient: QueryClient, api: ApiClient, publicKey: string): Promise<readonly string[] | undefined> {
  try {
    const list = await queryClient.fetchQuery({ ...devicesQuery(api), staleTime: 0 })
    return list.orgs.filter((one) => one.devices.some((listed) => listed.publicKey === publicKey)).map((one) => one.org)
  } catch {
    return undefined
  }
}

/**
 * Sends the removal for each org in turn, and says what each came to. A change whose answer did not come may have been written (`notKnown`), and one that failed was not
 * taken: either stops the run, and the orgs after it are not tried. The steps before it are kept, so that what they came to is still said.
 */
async function removalSteps<C>(orgs: RemovalPlan['signedIn'], calls: RemovalCalls<C>): Promise<readonly RemovalStep[]> {
  const steps: RemovalStep[] = []
  for (const { org, deviceId, signerId } of orgs) {
    if (signerId === undefined) continue
    const step = await stepOf(org, () => calls.sign(org, deviceId, signerId), calls.submit)
    steps.push(step)
    if (step.kind !== 'taken') break
  }
  return steps
}

interface RemovalCalls<C> {
  /** Signs one org's change in this browser: nothing has left it yet. */
  sign: (org: string, deviceId: string, signerId: string) => Promise<C>
  /** Sends the signed change to the node. */
  submit: (change: C) => Promise<unknown>
}

/** What one org's change came to. Only the call that sends it can fail after the change has left this browser: a failure to sign it is a failure. */
async function stepOf<C>(org: string, sign: () => Promise<C>, submit: (change: C) => Promise<unknown>): Promise<RemovalStep> {
  let change: C
  try {
    change = await sign()
  } catch (failure) {
    return { kind: 'failed', org, failure }
  }
  try {
    const result = await submit(change)
    return { kind: 'taken', org, answer: answerOf(result), isDelivered: isDelivered(result) }
  } catch (failure) {
    return isAnswerLost(failure) ? { kind: 'notKnown', org } : { kind: 'failed', org, failure }
  }
}

export interface RemoveConfirmationProps {
  device: Device
  ownKey: DeviceKey
  plan: RemovalPlan
  isOpen: boolean
  onDone: (notes: readonly NoteWords[]) => void
  onCancel: () => void
  /** The common dialog, whose files come with this one's. */
  Dialog: typeof ConfirmDialog
}

/** What is asked before a device is removed, and what removes it: this browser signs a change for each org that lists the device, and the node is asked what became of the ones it did not answer. */
export function RemoveConfirmation({ device, plan, ownKey, isOpen, onDone, onCancel, Dialog }: RemoveConfirmationProps) {
  const { t } = useI18n()
  const words = t.deviceRemoval
  // The row that the question is asked from says these two as well.
  const row = t.devicesPage.remove
  const short = t.settingsSigners
  const api = useApi()
  const queryClient = useQueryClient()
  const toast = useToast()
  const me = useRead(meQuery(api))
  const replaceKey = useReplaceDeviceKey()
  const isRemoved = useRef(false)
  const [problem, sayProblem] = useFailureHere()
  // What the node holds for a team that has not taken it yet ("Saved, not delivered"): a decision signed by the device being removed is
  // refused when the node tries again. The log entry names the signing device, so the confirmation counts only those.
  const log = useRead(allDecisionsQuery(api))
  // Stryker disable next-line StringLiteral: the name only keeps this key apart from other queries'; the public key in it is what tells one device's code from another's (tested).
  const code = useRead({ queryKey: ['pairing-code', device.publicKey], queryFn: () => pairingCodeOf(device.publicKey), staleTime: Infinity })
  const viewer = completeOf(me)
  const { names } = orgNames(viewer)
  const pairingCode = completeOf(code)
  const queued = completeOf(log)
  const remove = useMutation({
    onMutate: () => {
      isRemoved.current = false
      sayProblem(undefined)
    },
    mutationFn: async () => {
      // Stryker disable next-line all: the button is disabled until the account is read, so a click cannot reach this; the guard types the value.
      if (viewer === undefined) throw new Error(t.devicesPage.accountUnknown)
      const fresh = removalPlanOf(await queryClient.fetchQuery({ ...devicesQuery(api), staleTime: 0 }), device.publicKey, ownKey.publicKey)
      // Already gone from every org that listed it: nothing is left to sign.
      if (fresh.orgs.length === 0) {
        isRemoved.current = true
        if (fresh.isThisDevice) await replaceKey()
        return { waiting: [], removedFrom: [], stillIn: [] }
      }
      if (!isRemovable(fresh)) throw new Error(fresh.lastIn.length > 0 ? row.last(device.label, names(fresh.lastIn)) : row.stillIn(names(fresh.unsignedIn)))
      const steps = await removalSteps(fresh.signedIn, {
        sign: (org, deviceId, signerId) => signChange(ownKey, signerId, removeChangeFor(org, viewer.account.id, deviceId, new Date())),
        submit: (change) => api.calls(deviceChangeCalls).submitDeviceChange(change),
      })
      const outcome = removalOutcomeOf(steps, steps.some(mayHaveBeenWritten) ? await listedIn(queryClient, api, device.publicKey) : undefined)
      // Nothing was sent, or every change was refused: the removal failed, and the first failure says why.
      if (outcome.failed !== undefined && !steps.some(mayHaveBeenWritten)) throw outcome.failed.failure
      const waiting: readonly NoteWords[] = [
        ...(outcome.isPendingRoot ? [{ what: short.removalWaits, more: short.finishRemoval, command: 'agency root-sign' }] : []),
        ...outcome.messages.map((what) => ({ what })),
        ...(outcome.isHandedOn ? [{ what: short.removalHandedOn, more: short.waitingResult }] : []),
        ...(outcome.isNotKnown ? [{ what: short.removalNotKnown, more: short.unknownResult, isTrouble: true }] : []),
        ...(outcome.failed === undefined ? [] : [{ what: words.failed, more: deviceWriteFailure(t, words.failed, outcome.failed.failure), isTrouble: true }]),
      ]
      isRemoved.current = waiting.length === 0
      // The org has revoked this browser's key once the removal is done (not while it is only held, handed on, or not known): it makes a new one, and the
      // screen offers to add that, never the revoked one.
      if (fresh.isThisDevice && waiting.length === 0) await replaceKey()
      return { waiting, removedFrom: outcome.removedFrom, stillIn: [...fresh.unsignedIn] }
    },
    onSuccess: ({ waiting, removedFrom, stillIn }) => {
      const left = stillIn.length > 0 ? [{ what: short.stillIn(names(stillIn)), more: row.stillIn(names(stillIn)) }] : []
      // Where the device is removed and where it is still listed (this browser cannot sign there, or the removal there is not done) are said apart: "can never sign again" is said only of the orgs it left.
      if (waiting.length === 0) toast(stillIn.length > 0 ? words.removedFrom(device.label, names(removedFrom)) : plan.isThisDevice ? words.removedThis : words.removed(device.label))
      else if (removedFrom.length > 0) toast(words.removedFrom(device.label, names(removedFrom)))
      onDone(withoutRepeats([...waiting, ...left]))
    },
    onError: (failure) => {
      if (!isRemoved.current) return sayProblem(deviceWriteFailure(t, words.failed, failure))
      toast(words.newKeyFailed(messageOf(failure)), 'error')
      onDone([])
    },
    onSettled: () => queryClient.invalidateQueries({ queryKey: DEVICES_KEY }),
  })
  return (
    <Dialog
      isOpen={isOpen}
      onClose={() => { sayProblem(undefined); onCancel() }}
      title={words.title(device.label)}
      words={{ confirm: words.confirm, cancel: words.cancel, pending: words.removing }}
      onConfirm={() => remove.mutate()}
      isPending={remove.isPending}
      problem={problem}
      canConfirm={viewer !== undefined && pairingCode !== undefined}
    >
      <div className="signers-said">
        {pairingCode === undefined ? null : <p>{words.body(device.label, pairingCode)}</p>}
        {plan.orgs.length > 1 ? <p>{words.fromOrgs(names(plan.signedIn.map((one) => one.org)))}</p> : null}
        {plan.isThisDevice ? <p>{words.thisDevice}</p> : null}
        {plan.unsignedIn.length > 0 ? <p>{row.stillIn(names(plan.unsignedIn))}</p> : null}
        {queued === undefined ? null : <QueuedDecisions count={queuedCount(queued.entries, plan.orgs)} isThisDevice={plan.isThisDevice} label={device.label} />}
      </div>
    </Dialog>
  )
}
