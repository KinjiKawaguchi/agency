import { type QueryClient, useMutation, useQueryClient } from '@tanstack/react-query'
import { lazy, Suspense, useRef, useState } from 'react'
import type { ApiClient } from '@/api/client'
import { useApi } from '@/api/context'
import type { Device, DeviceList } from '@/api/clientApi'
import { allDecisionsQuery, DEVICES_KEY, devicesQuery, meQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import type { OutboxEntry } from '@/outbox/entry'
import { useOutbox } from '@/outbox/OutboxProvider'
import { completeOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { answerOf } from '@/rootchange/changes'
import { useToast } from '@/shared/Toasts'
import { signChange } from '@/device/changes'
import type { DeviceKey } from '@/device/deviceKey'
import { deviceWriteFailure } from '@/device/deviceWriteFailure'
import { pairingCodeOf } from '@/device/fingerprint'
import { Button } from '@/shared/ui/button'
import { Note, withoutRepeats, type NoteWords } from './Note'
import { QueuedDecisions } from './QueuedDecisions'
import { queuedCount } from '@/device/queuedCount'
import { isRemovable, removalPlanOf, removeChangeFor, type RemovalPlan } from '@/device/removal'
import { mayHaveBeenWritten, removalOutcomeOf, type RemovalStep } from '@/device/removalOutcome'
import { isAnswerLost } from '@/api/answerLost'
import { useReplaceDeviceKey } from '@/device/useDeviceKey'
import { useFailureHere } from '@/device/useFailureHere'
import '@/i18n/areas/devicesPage'
import '@/i18n/areas/settingsSigners'
import { deviceChangeCalls } from '@/api/calls/deviceChanges'
import { askAgain } from '@/shared/lib/loading'

const ConfirmDialog = lazy(() => askAgain(() => import('@/shared/ui/confirm-dialog')).then((module) => ({ default: module.ConfirmDialog })))

const messageOf = (failure: unknown): string => (failure instanceof Error ? failure.message : String(failure))

interface Props {
  device: Device
  list: DeviceList
  ownKey: DeviceKey
}

/**
 * The way to remove one of the account's devices: a button, then a confirmation that names the device by its label and pairing
 * code and says it can never sign again. This browser signs the removal for every org that lists the device (one change each,
 * docs/glossary.md "Remove a device"); the device leaves the list when the node stops listing it, never before.
 */
export function RemoveDevice({ device, list, ownKey }: Props) {
  const { t } = useI18n()
  const words = t.devicesPage.remove
  const short = t.settingsSigners
  const plan = removalPlanOf(list, device.publicKey, ownKey.publicKey)
  // The confirmation stays in the tree once it was asked for, so that it can close as smoothly as it opened.
  const [asked, setAsked] = useState<'never' | 'open' | 'closed'>('never')
  const [told, setTold] = useState<readonly NoteWords[]>([]) /* stand-in-ok(device): what this click was told by the node, kept in this row */
  const kept = keptBy(plan, useOutbox().entries)
  if (kept > 0) return <Note note={{ what: short.unsent(kept), more: words.keptFirst(kept) }} />
  if (plan.lastIn.length > 0) return <Note note={{ what: plan.orgs.length > 1 ? short.onlyOneIn(plan.lastIn.join(', ')) : short.onlyOne, more: words.last(device.label, plan.lastIn.join(', ')) }} />
  if (!isRemovable(plan)) {
    // Listed only where this browser cannot sign: it cannot be removed from here, and the row says where it stays listed (also right after a removal that left it there).
    const stays = plan.unsignedIn.join(', ')
    return withoutRepeats([...told, ...(plan.unsignedIn.length > 0 ? [{ what: short.stillIn(stays), more: words.stillIn(stays) }] : [])]).map((note) => <Note key={`${note.what}${note.more}`} note={note} />)
  }
  return (
    <>
      <Button className="signers-remove" type="button" variant="outline" size="sm" aria-label={words.buttonFor(device.label)} onClick={() => { setTold([]); setAsked('open') }}>
        {words.button}
      </Button>
      {asked === 'never' ? null : (
        <Suspense fallback={null}>
          <Confirmation device={device} plan={plan} ownKey={ownKey} isOpen={asked === 'open'} onDone={(notes) => { setAsked('closed'); setTold(notes) }} onCancel={() => setAsked('closed')} />
        </Suspense>
      )}
      {told.map((note) => (
        <Note key={`${note.what}${note.more}`} note={note} role="status" />
      ))}
    </>
  )
}

/**
 * How many decisions kept in this browser for sending were signed by the device being removed (only this browser's own device ever signed
 * one here): its key is revoked by the removal, so they could never be taken (docs/protocol.md, "Devices": a removal takes effect for envelopes still waiting too).
 */
export const keptBy = (plan: RemovalPlan, entries: readonly OutboxEntry[]): number =>
  // A message is not counted: it is good for an hour only, and one that was refused is written again as a new message, signed again.
  entries.filter((entry) => entry.kind !== 'message' && plan.orgs.some((one) => one.deviceId === entry.envelope.signer)).length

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

function Confirmation({ device, plan, ownKey, isOpen, onDone, onCancel }: Pick<Props, 'device' | 'ownKey'> & { plan: RemovalPlan; isOpen: boolean; onDone: (notes: readonly NoteWords[]) => void; onCancel: () => void }) {
  const { t } = useI18n()
  const words = t.devicesPage.remove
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
  const pairingCode = completeOf(code)
  const queued = completeOf(log)
  const pendingWords = `${words.pendingRoot[0]}agency root-sign${words.pendingRoot[1]}`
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
      if (!isRemovable(fresh)) throw new Error(fresh.lastIn.length > 0 ? words.last(device.label, fresh.lastIn.join(', ')) : words.stillIn(fresh.unsignedIn.join(', ')))
      const steps = await removalSteps(fresh.signedIn, {
        sign: (org, deviceId, signerId) => signChange(ownKey, signerId, removeChangeFor(org, viewer.account.id, deviceId, new Date())),
        submit: (change) => api.calls(deviceChangeCalls).submitDeviceChange(change),
      })
      const outcome = removalOutcomeOf(steps, steps.some(mayHaveBeenWritten) ? await listedIn(queryClient, api, device.publicKey) : undefined)
      // Nothing was sent, or every change was refused: the removal failed, and the first failure says why.
      if (outcome.failed !== undefined && !steps.some(mayHaveBeenWritten)) throw outcome.failed.failure
      const waiting: readonly NoteWords[] = [
        ...(outcome.isPendingRoot ? [{ what: short.removalWaits, more: pendingWords }] : []),
        ...outcome.messages.map((what) => ({ what })),
        ...(outcome.isHandedOn ? [{ what: short.removalHandedOn, more: words.handedOn }] : []),
        ...(outcome.isNotKnown ? [{ what: short.removalNotKnown, more: words.notKnown, isTrouble: true }] : []),
        ...(outcome.failed === undefined ? [] : [{ what: words.failed, more: deviceWriteFailure(t, words.failed, outcome.failed.failure), isTrouble: true }]),
      ]
      isRemoved.current = waiting.length === 0
      // The org has revoked this browser's key once the removal is done (not while it is only held, handed on, or not known): it makes a new one, and the
      // screen offers to add that, never the revoked one.
      if (fresh.isThisDevice && waiting.length === 0) await replaceKey()
      return { waiting, removedFrom: outcome.removedFrom, stillIn: [...fresh.unsignedIn] }
    },
    onSuccess: ({ waiting, removedFrom, stillIn }) => {
      const left = stillIn.length > 0 ? [{ what: short.stillIn(stillIn.join(', ')), more: words.stillIn(stillIn.join(', ')) }] : []
      // Where the device is removed and where it is still listed (this browser cannot sign there, or the removal there is not done) are said apart: "can never sign again" is said only of the orgs it left.
      if (waiting.length === 0) toast(stillIn.length > 0 ? words.removedFrom(device.label, removedFrom.join(', ')) : plan.isThisDevice ? words.removedThis : words.removed(device.label))
      else if (removedFrom.length > 0) toast(words.removedFrom(device.label, removedFrom.join(', ')))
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
    <ConfirmDialog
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
        {plan.orgs.length > 1 ? <p>{words.fromOrgs(plan.orgs.map((one) => one.org).join(', '))}</p> : null}
        {plan.isThisDevice ? <p>{words.thisDevice}</p> : null}
        {plan.unsignedIn.length > 0 ? <p>{words.stillIn(plan.unsignedIn.join(', '))}</p> : null}
        {queued === undefined ? null : <QueuedDecisions count={queuedCount(queued.entries, plan.orgs)} isThisDevice={plan.isThisDevice} label={device.label} />}
      </div>
    </ConfirmDialog>
  )
}
