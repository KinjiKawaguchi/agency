import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useId, useState, type FormEvent } from 'react'
import { deviceChangeCalls } from '@/api/calls/deviceChanges'
import { useApi } from '@/api/context'
import type { Device, DeviceList } from '@/api/clientApi'
import { DEVICES_KEY, devicesQuery, meQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { completeOf, useRead } from '@/shared/reading'
import { answerOf } from '../../model/signers/changeAnswer'
import { useToast } from '@/shared/Toasts'
import { Button } from '@/shared/ui/button'
import { Field, FieldError, FieldLabel } from '@/shared/ui/field'
import { Input } from '@/shared/ui/input'
import { SaveButton } from '@/shared/ui/save-button'
import { signChange } from '../../model/signers/changes'
import type { DeviceKey } from '@/entities/device-key'
import { deviceWriteReason } from '../../model/signers/deviceWriteFailure'
import { labelOf, labelProblem, renameChangeFor, renamePlanOf, stillOldIn, type RenameOutcome } from '../../model/signers/rename'
import { useFailureHere } from '../../model/signers/useFailureHere'
import type { NoteWords } from './Note'
import { orgNames } from './orgNames'
import '@/i18n/areas/devicesPage'
import '@/i18n/areas/settingsSigners'

/** No org took the new name: the field stays open with what was written, and says why. */
class NowhereRenamed extends Error {}

export interface RenameFormProps {
  device: Device
  list: DeviceList
  ownKey: DeviceKey
  onDone: (notes: readonly NoteWords[]) => void
  onCancel: () => void
}

/** The field with a device's name, and what signs the new one for each org where this browser is added. */
export function RenameForm({ device, list, ownKey, onDone, onCancel }: RenameFormProps) {
  const { t } = useI18n()
  const words = t.devicesPage.rename
  const api = useApi()
  const queryClient = useQueryClient()
  const toast = useToast()
  const me = useRead(meQuery(api))
  const viewer = completeOf(me)
  const { name, names } = orgNames(viewer)
  const id = useId()
  const [failure, sayProblem] = useFailureHere()
  const [draft, setDraft] = useState(device.label)
  const label = labelOf(draft)
  const problem = labelProblem(label)
  const hasSomethingToSend = renamePlanOf(list, device.publicKey, ownKey.publicKey, label).signedIn.length > 0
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
      if (renamed.length + held.length === 0 && failed.length > 0) throw new NowhereRenamed(failed.map((one) => words.failedIn(name(one.org), one.message)).join(' '))
      return { renamed, held, failed, notSigned: fresh.unsignedIn }
    },
    onSuccess: (outcome) => {
      const behind = stillOldIn(outcome)
      if (behind.length === 0) toast(words.renamed(label))
      else if (outcome.renamed.length > 0) toast(words.renamedIn(label, names(outcome.renamed)))
      onDone([
        ...(outcome.notSigned.length > 0 ? [{ what: words.notAddedIn(names(outcome.notSigned)) }] : []),
        ...(outcome.held.length > 0 ? [{ what: t.settingsSigners.renameWaits, more: t.settingsSigners.finishRename, command: 'agency root-sign' }] : []),
        ...outcome.failed.map((one) => ({ what: words.failedIn(name(one.org), one.message), isTrouble: true })),
        ...(behind.length > 0 ? [{ what: words.stillOld(names(behind)) }] : []),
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
