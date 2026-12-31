import { lazy, Suspense, useState } from 'react'
import type { Device, DeviceList } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import type { OutboxEntry } from '@/outbox/entry'
import { useOutbox } from '@/outbox/OutboxProvider'
import type { DeviceKey } from '@/device/deviceKey'
import { askAgain } from '@/shared/lib/loading'
import { Button } from '@/shared/ui/button'
import { Note, withoutRepeats, type NoteWords } from './Note'
import type { RemoveConfirmationProps } from './RemoveConfirmation'
import { isRemovable, removalPlanOf, type RemovalPlan } from '@/device/removal'
import { useRowNames } from './orgNames'
import '@/i18n/areas/devicesPage'
import '@/i18n/areas/settingsSigners'

/** The question and what carries the removal out, with the dialog it is asked in: loaded when the button is first pressed, so they are no part of the settings' weight. */
const Confirmation = lazy(async () => {
  const [{ RemoveConfirmation }, { ConfirmDialog }] = await Promise.all([askAgain(() => import('./RemoveConfirmation')), askAgain(() => import('@/shared/ui/confirm-dialog'))])
  return { default: (props: Omit<RemoveConfirmationProps, 'Dialog'>) => <RemoveConfirmation {...props} Dialog={ConfirmDialog} /> }
})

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
  const { names } = useRowNames()
  const words = t.devicesPage.remove
  const short = t.settingsSigners
  const plan = removalPlanOf(list, device.publicKey, ownKey.publicKey)
  // The confirmation stays in the tree once it was asked for, so that it can close as smoothly as it opened.
  const [asked, setAsked] = useState<'never' | 'open' | 'closed'>('never')
  const [told, setTold] = useState<readonly NoteWords[]>([]) /* stand-in-ok(device): what this click was told by the node, kept in this row */
  const kept = keptBy(plan, useOutbox().entries)
  if (kept > 0) return <Note note={{ what: short.unsent(kept), more: words.keptFirst(kept) }} />
  if (plan.lastIn.length > 0) return <Note note={{ what: plan.orgs.length > 1 ? short.onlyOneIn(names(plan.lastIn)) : short.onlyOne, more: words.last(device.label, names(plan.lastIn)) }} />
  if (!isRemovable(plan)) {
    // Listed only where this browser cannot sign: it cannot be removed from here, and the row says where it stays listed (also right after a removal that left it there).
    const stays = names(plan.unsignedIn)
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
