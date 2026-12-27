import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useId, useRef, useState, type FormEvent } from 'react'
import { deviceChangeCalls } from '@/api/calls/deviceChanges'
import { useApi } from '@/api/context'
import type { Device, DeviceList } from '@/api/clientApi'
import { aboutQuery, DEVICES_KEY, devicesQuery, meQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { completeOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { answerOf } from '@/rootchange/changes'
import { useToast } from '@/shared/Toasts'
import { Button } from '@/shared/ui/button'
import { Field, FieldError, FieldLabel } from '@/shared/ui/field'
import { Input } from '@/shared/ui/input'
import { SaveButton } from '@/shared/ui/save-button'
import { signChange } from '@/device/changes'
import type { DeviceKey } from '@/device/deviceKey'
import { deviceWriteReason } from '@/device/deviceWriteFailure'
import { labelOf, labelProblem, labelsApart, renameChangeFor, renamePlanOf, stillOldIn, type RenameOutcome } from '@/device/rename'
import { useFailureHere } from '@/device/useFailureHere'
import { Icon } from '@/icons/Icon'
import { Fold } from '../parts/Section'
import { Note, withoutRepeats, type NoteWords } from './Note'
import '@/i18n/areas/devicesPage'
import '@/i18n/areas/settingsSigners'

/** No org took the new name: the field stays open with what was written, and says why. */
class NowhereRenamed extends Error {}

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
  const [told, setTold] = useState<readonly NoteWords[]>([]) /* stand-in-ok(device): what this save was told by the node, kept in this row */
  const pencil = useRef<HTMLButtonElement>(null)
  if (about === undefined || !about.capabilities.includes('deviceRename')) return null
  // With no label asked for, every org that lists the device still gives "the old one": the plan says where this browser can sign at all.
  const plan = renamePlanOf(list, device.publicKey, ownKey.publicKey, '')
  const apart = labelsApart(plan)
  const canSign = plan.signedIn.length > 0
  const notes = withoutRepeats([...told, ...(canSign ? [] : [{ what: words.notAddedIn(plan.unsignedIn.join(', ')) }]), ...(apart.length > 0 ? [{ what: words.apart(apart) }] : [])])
  // It opens the field and never closes it: a press while the change is being signed would take away what the save says.
  const open = (): void => {
    if (isEditing) return
    setTold([])
    setEditing(true)
  }
  const close = (): void => {
    setEditing(false)
    pencil.current?.focus()
  }
  return (
    <>
      {canSign ? (
        <Button ref={pencil} className="signers-rename" type="button" variant="ghost" size="icon" aria-label={words.buttonFor(device.label)} aria-expanded={isEditing} aria-disabled={isEditing} onClick={open}>
          <Icon name="edit" />
        </Button>
      ) : null}
      <div className="signers-editor">
        <Fold isOpen={isEditing}>{isEditing ? <Editor device={device} list={list} ownKey={ownKey} onDone={(said) => { close(); setTold(said) }} onCancel={close} /> : null}</Fold>
      </div>
      {notes.map((note) => (
        <Note key={`${note.what}${note.more}`} note={note} />
      ))}
    </>
  )
}

function Editor({ device, list, ownKey, onDone, onCancel }: Props & { onDone: (notes: readonly NoteWords[]) => void; onCancel: () => void }) {
  const { t } = useI18n()
  const words = t.devicesPage.rename
  const api = useApi()
  const queryClient = useQueryClient()
  const toast = useToast()
  const me = useRead(meQuery(api))
  const viewer = completeOf(me)
  const id = useId()
  const [failure, sayProblem] = useFailureHere()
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
          else failed.push({ org, message: answer.message })
        } catch (failure) {
          failed.push({ org, message: deviceWriteReason(t, failure) })
        }
      }
      if (renamed.length + held.length === 0 && failed.length > 0) throw new NowhereRenamed(failed.map((one) => words.failedIn(one.org, one.message)).join(' '))
      return { renamed, held, failed, notSigned: fresh.unsignedIn }
    },
    onSuccess: (outcome) => {
      const behind = stillOldIn(outcome)
      if (behind.length === 0) toast(words.renamed(label))
      else if (outcome.renamed.length > 0) toast(words.renamedIn(label, outcome.renamed.join(', ')))
      onDone([
        ...(outcome.notSigned.length > 0 ? [{ what: words.notAddedIn(outcome.notSigned.join(', ')) }] : []),
        ...(outcome.held.length > 0 ? [{ what: t.settingsSigners.renameWaits, more: pendingWords }] : []),
        ...outcome.failed.map((one) => ({ what: words.failedIn(one.org, one.message), isTrouble: true })),
        ...(behind.length > 0 ? [{ what: words.stillOld(behind.join(', ')) }] : []),
      ])
    },
    onMutate: () => sayProblem(undefined),
    onError: (failure) => sayProblem(failure instanceof NowhereRenamed ? failure.message : words.failed(deviceWriteReason(t, failure))),
    onSettled: () => queryClient.invalidateQueries({ queryKey: DEVICES_KEY }),
  })
  const save = (event: FormEvent): void => {
    event.preventDefault()
    if (problem === undefined && hasSomethingToSend && viewer !== undefined && !rename.isPending) rename.mutate()
  }
  return (
    <form className="signers-form" aria-label={words.formFor(device.label)} onSubmit={save}>
      <Field data-invalid={problem !== undefined}>
        <FieldLabel htmlFor={id}>{words.field}</FieldLabel>
        <Input
          id={id}
          value={draft}
          aria-invalid={problem !== undefined}
          aria-describedby={problem === undefined ? undefined : `${id}-problem`}
          readOnly={rename.isPending}
          autoFocus
          onChange={(event) => {
            setDraft(event.target.value)
            // What was wrong with the last try is not said of a name that has not been tried.
            rename.reset()
            sayProblem(undefined)
          }}
        />
        {problem === undefined ? null : <FieldError id={`${id}-problem`}>{words.problems[problem]}</FieldError>}
      </Field>
      {failure === undefined ? null : <FieldError>{failure}</FieldError>}
      <div className="signers-buttons">
        <SaveButton
          type="submit"
          status={rename.status}
          words={{ idle: words.save, pending: words.saving, success: words.saved, error: words.saveAgain }}
          disabled={problem !== undefined || !hasSomethingToSend || viewer === undefined}
        />
        <Button type="button" variant="ghost" disabled={rename.isPending} onClick={() => { sayProblem(undefined); onCancel() }}>
          {words.cancel}
        </Button>
      </div>
    </form>
  )
}
