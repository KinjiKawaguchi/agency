import type { ReactNode } from 'react'
import type { WaitingClaim } from '@/api/calls/seatClaims'
import type { ChangeKind, OrgMembers, RootChangeRef } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import type { Messages } from '@/i18n/en'
import type { Around } from '@/i18n/en/around'
import { describeChange, useHeldNames, type HeldNames } from '@/entities/root-change-wording'
import { printable } from '@/shared/printable'
import { Info } from '@/shared/ui/info'
import { isConfirmationOf } from '../approvals/claimRules'
import { KindIcon } from '../kind/KindIcon'
import '@/i18n/areas/members'
import '@/i18n/areas/rootChanges'

const ADDS: ReadonlySet<string> = new Set(['addMember', 'addDevice', 'claimSeat', 'addKpi', 'setAim'] satisfies RootChangeRef['kind'][])
const REMOVES: ReadonlySet<string> = new Set(['removeDevice', 'clearAim', 'clearTarget', 'clearUnitBudget'] satisfies RootChangeRef['kind'][])
/** Whether it adds, changes or removes. A kind of a later node, which this page does not know, changes something. */
const markOf = ({ kind, replaces }: RootChangeRef): ChangeKind => (ADDS.has(kind) && replaces === undefined ? 'added' : REMOVES.has(kind) ? 'removed' : 'changed')

interface Named {
  id: string
  label: string
}
/** The name of one by its id: with the id beside it where another has the same name, and the id alone where the list does not have it. */
function nameIn(list: readonly Named[], id: string): string {
  const label = list.find((one) => one.id === id)?.label
  if (label === undefined) return id
  return list.filter((one) => one.label === label).length === 1 ? printable(label) : `${printable(label)} (${id})`
}

/**
 * A change of a device by the name of its person, which stands in bold, and the name of the device. Nothing where the page does not have both names: a bare id is then said by the sentence that
 * calls it a device.
 */
function deviceChange({ org, kind, member, device, label }: RootChangeRef, { members }: OrgMembers, names: HeldNames, words: Messages['members']['heldDevice']): ReactNode {
  const id = names.memberOf(org, member)
  const person = members.find((one) => one.id === id)
  if (person === undefined) return undefined
  const said = (around: Around) => <>{around[0]}<b>{nameIn(members, person.id)}</b>{around[1]}</>
  if (kind === 'addDevice') return label === undefined ? undefined : said(words.add(printable(label)))
  const listed = person.devices.find((one) => one.id === device)
  if (listed === undefined) return undefined
  const name = printable(listed.label)
  const idBeside = person.devices.filter((one) => one.label === listed.label).length === 1 ? undefined : listed.id
  if (kind === 'removeDevice') return said(words.remove(name, idBeside))
  return kind === 'renameDevice' && label !== undefined ? said(words.rename(name, printable(label), idBeside)) : undefined
}

/**
 * The change with the names that the page has for whom it is about. A change of a device carries the person's account, which only the org's definition ties to their id: without it the change
 * stays as the node sent it, since another person's id may read the same. A seat is named among the seats of the list, and so not again from the definition, and every other kind says whom it is about by itself.
 */
function named(change: RootChangeRef, { members, seats }: OrgMembers, names: HeldNames): RootChangeRef {
  if (change.kind === 'claimSeat') return { ...change, member: nameIn(seats, change.member) }
  if (change.device === undefined) return change
  const id = names.memberOf(change.org, change.member)
  const person = members.find((one) => one.id === id)
  return person === undefined ? change : { ...change, member: nameIn(members, person.id), device: nameIn(person.devices, change.device) }
}

/** The changes that wait for the root key, a line each, while there are any. A confirmation that a waiting claim's card says is not said again. */
export function HeldChanges({ members, orgLabel, claims }: { members: OrgMembers; orgLabel: string; claims: readonly WaitingClaim[] | undefined }) {
  const { t, fmt } = useI18n()
  const text = t.members
  const held = members.held ?? [] /* stand-in-ok(optional): the node leaves `held` out when nothing waits, in an answer that has come */
  const names = useHeldNames(held)
  const listed = held.filter((change) => claims === undefined || !claims.some((claim) => isConfirmationOf(change, claim)))
  if (listed.length === 0) return null
  return (
    <ul className="mb-held" aria-label={text.held}>
      {listed.map((change) => (
        <li key={change.id}>
          <KindIcon kind={markOf(change)} />
          <span className="mb-change">{deviceChange(change, members, names, text.heldDevice) ?? describeChange(named(change, members, names), t.rootChanges, { ...names, seat: () => undefined })}</span>
          <span className="mb-waits">
            <Info label={text.aboutHeld} said={text.heldWaits}>
              {text.heldWhy(orgLabel, fmt.relative(change.receivedAt, t.time.justNow))}
            </Info>
          </span>
        </li>
      ))}
    </ul>
  )
}
