import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useState, type FormEvent } from 'react'
import { deviceChangeCalls } from '../api/calls/deviceChanges'
import { useApi } from '../api/context'
import type { Device, DeviceList } from '../api/clientApi'
import { aboutQuery, DEVICES_KEY, devicesQuery, meQuery } from '../api/queries'
import { useI18n } from '../i18n'
import { completeOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { answerOf } from '../rootchange/changes'
import { useToast } from '../shared/Toasts'
import { signChange } from './changes'
import type { DeviceKey } from './deviceKey'
import { deviceWriteFailure } from './deviceWriteFailure'
import { labelOf, labelProblem, labelsApart, renameChangeFor, renamePlanOf, stillOldIn, type RenameOutcome } from './rename'
import '../i18n/areas/devicesPage'

interface Props {
  device: Device
  list: DeviceList
  ownKey: DeviceKey
}

/**
 * The way to rename one of the account's devices: a button, then a field with the name and Save. A device is one thing to the person but each org lists it on its own, so
 * this browser signs the rename for every org that lists the device and where this browser is added (one change each, docs/glossary.md "Rename a device"), and says which
 * orgs still give the old name when it could not be done in all of them. Offered only toward a node that lists `deviceRename`.
 */
export function RenameDevice({ device, list, ownKey }: Props) {
  const { t } = useI18n()
  const words = t.devicesPage.rename
  const about = completeOf(useRead(aboutQuery(useApi())))
  const [isEditing, setEditing] = useState(false)
  const [told, setTold] = useState<readonly string[]>([]) /* stand-in-ok(device): what this save was told by the node, kept in this row */
  if (about === undefined || !about.capabilities.includes('deviceRename')) return null
  // With no label asked for, every org that lists the device still gives "the old one": the plan says where this browser can sign at all.
  const plan = renamePlanOf(list, device.publicKey, ownKey.publicKey, '')
  const apart = labelsApart(plan)
  const canSign = plan.signedIn.length > 0
  const notes = [...new Set([...told, ...(canSign ? [] : [words.notAddedIn(plan.unsignedIn.join(', '))]), ...(apart.length > 0 ? [words.apart(apart)] : [])])]
  return (
    <div className="device-remove">
      {isEditing ? (
        <Editor device={device} list={list} ownKey={ownKey} onDone={(messages) => { setEditing(false); setTold(messages) }} onCancel={() => setEditing(false)} />
      ) : canSign ? (
        <button className="btn small" type="button" aria-label={words.buttonFor(device.label)} onClick={() => { setTold([]); setEditing(true) }}>
          {words.button}
        </button>
      ) : null}
      {notes.map((message) => (
        <p key={message} className="muted device-remove-note">{message}</p>
      ))}
    </div>
  )
}

function Editor({ device, list, ownKey, onDone, onCancel }: Props & { onDone: (messages: readonly string[]) => void; onCancel: () => void }) {
  const { t } = useI18n()
  const words = t.devicesPage.rename
  const api = useApi()
  const queryClient = useQueryClient()
  const toast = useToast()
  const me = useRead(meQuery(api))
  const viewer = completeOf(me)
  const [draft, setDraft] = useState(device.label)
  const label = labelOf(draft)
  const problem = labelProblem(label)
  const hasSomethingToSend = renamePlanOf(list, device.publicKey, ownKey.publicKey, label).signedIn.length > 0
  const pendingWords = `${words.pendingRoot[0]}agency root-sign${words.pendingRoot[1]}`
  const rename = useMutation({
    mutationFn: async (): Promise<RenameOutcome> => {
      // Stryker disable next-line all: the button is disabled until the account is read, so a click cannot reach this; the guard types the value.
      if (viewer === undefined) throw new Error(t.devicesPage.accountUnknown)
      const fresh = renamePlanOf(await queryClient.fetchQuery({ ...devicesQuery(api), staleTime: 0 }), device.publicKey, ownKey.publicKey, label)
      if (fresh.orgs.length === 0) throw new Error(words.gone)
      const renamed: string[] = []
      const held: string[] = []
      const failed: Array<{ org: string; message: string }> = []
      for (const { org, deviceId, signerId } of fresh.signedIn) {
        if (signerId === undefined) continue
        // One org's failure must not keep the others from being asked: each org is its own change, and the person is told where it did not go through.
        try {
          const answer = answerOf(await api.calls(deviceChangeCalls).submitDeviceChange(await signChange(ownKey, signerId, renameChangeFor(org, viewer.account.id, deviceId, label, new Date()))))
          if (answer.status === 'done') renamed.push(org)
          else if (answer.status === 'pending') held.push(org)
          else failed.push({ org, message: t.app.writeFailure(words.failedIn(org), answer.message) })
        } catch (failure) {
          failed.push({ org, message: deviceWriteFailure(t, words.failedIn(org), failure) })
        }
      }
      return { renamed, held, failed, notSigned: fresh.unsignedIn }
    },
    onSuccess: (outcome) => {
      const behind = stillOldIn(outcome)
      if (behind.length === 0) toast(words.renamed(label))
      else if (outcome.renamed.length > 0) toast(words.renamedIn(label, outcome.renamed.join(', ')))
      onDone([
        ...(outcome.notSigned.length > 0 ? [words.notAddedIn(outcome.notSigned.join(', '))] : []),
        ...(outcome.held.length > 0 ? [pendingWords] : []),
        ...outcome.failed.map((one) => one.message),
        ...(behind.length > 0 ? [words.stillOld(behind.join(', '))] : []),
      ])
    },
    onError: (failure) => toast(deviceWriteFailure(t, words.failed, failure), 'error'),
    onSettled: () => queryClient.invalidateQueries({ queryKey: DEVICES_KEY }),
  })
  const save = (event: FormEvent): void => {
    event.preventDefault()
    if (problem === undefined && hasSomethingToSend && viewer !== undefined && !rename.isPending) rename.mutate()
  }
  return (
    <form className="device-remove-panel" aria-label={words.formFor(device.label)} onSubmit={save}>
      <label className="device-field">
        <span>{words.field}</span>
        <input className="input" value={draft} aria-invalid={problem !== undefined} onChange={(event) => setDraft(event.target.value)} disabled={rename.isPending} autoFocus />
      </label>
      {problem === undefined ? null : <p className="device-invalid" role="alert">{words.problems[problem]}</p>}
      <div className="device-remove-actions">
        <button className="btn primary" type="submit" disabled={rename.isPending || problem !== undefined || !hasSomethingToSend || viewer === undefined}>
          {rename.isPending ? words.saving : words.save}
        </button>
        <button className="btn" type="button" disabled={rename.isPending} onClick={onCancel}>
          {words.cancel}
        </button>
      </div>
    </form>
  )
}
