import { useEffect, useRef, useState } from 'react'
import { useApi } from '@/api/context'
import type { Device, DeviceList } from '@/api/clientApi'
import { aboutQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { completeOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { onDemand, OnDemandPart, whenIdle } from '@/shared/lib/loading'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { Button } from '@/shared/ui/button'
import type { DeviceKey } from '@/device/deviceKey'
import { labelsApart, renamePlanOf } from '@/device/rename'
import { Icon } from '@/icons/Icon'
import { Fold } from '../parts/Section'
import { Note, withoutRepeats, type NoteWords } from './Note'
import { useRowNames } from './orgNames'
import '@/i18n/areas/devicesPage'
import '@/i18n/areas/settingsSigners'

/** The field and what signs the new name: loaded once the page is idle, or as the button is pressed, so they are no part of the settings' weight. */
const renameForm = onDemand(async () => (await import('./RenameForm')).RenameForm)

/** Loads it ahead of the press; the press itself says so where it does not come. */
const warm = (): void => void renameForm.load().catch(() => undefined)

/** The room of the form: its label, its field and its buttons. */
const SHAPE = (
  <Loading>
    <div className="signers-form signers-form-shape">
      <Skeleton kind="short" />
      <Skeleton kind="box" />
      <Skeleton kind="box" />
    </div>
  </Loading>
)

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
  const { name, names } = useRowNames()
  const words = t.devicesPage.rename
  const about = completeOf(useRead(aboutQuery(useApi())))
  const [isEditing, setEditing] = useState(false)
  const [told, setTold] = useState<readonly NoteWords[]>([]) /* stand-in-ok(device): what this save was told by the node, kept in this row */
  const pencil = useRef<HTMLButtonElement>(null)
  const isOffered = about?.capabilities.includes('deviceRename') === true
  useEffect(() => (isOffered ? whenIdle(warm) : undefined), [isOffered])
  if (!isOffered) return null
  // With no label asked for, every org that lists the device still gives "the old one": the plan says where this browser can sign at all.
  const plan = renamePlanOf(list, device.publicKey, ownKey.publicKey, '')
  const apart = labelsApart(plan)
  const canSign = plan.signedIn.length > 0
  const notes = withoutRepeats([...told, ...(canSign ? [] : [{ what: words.notAddedIn(names(plan.unsignedIn)) }]), ...(apart.length > 0 ? [{ what: words.apart(apart.map((part) => ({ ...part, orgs: part.orgs.map(name) }))) }] : [])])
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
        <Fold isOpen={isEditing}>
          {isEditing ? (
            <OnDemandPart source={renameForm} shape={SHAPE}>
              {(RenameForm) => <RenameForm device={device} list={list} ownKey={ownKey} onDone={(said) => { close(); setTold(said) }} onCancel={close} />}
            </OnDemandPart>
          ) : null}
        </Fold>
      </div>
      {notes.map((note) => (
        <Note key={`${note.what}${note.more}`} note={note} />
      ))}
    </>
  )
}
