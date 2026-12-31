import type { DeviceChange, DeviceList } from '@/api/clientApi'
import { deviceIdIn } from '@/entities/device-key'
import { timestampOf } from '@/shared/signed-text'

/** The most characters a label has: the node refuses a longer one (docs/protocol.md, "Devices"). */
export const MAX_LABEL = 80

/** One org that lists the device being renamed. */
export interface OrgRename {
  org: string
  /** The id the device has in this org. */
  deviceId: string
  /** The label the org gives it now. */
  label: string
  /** The id this browser's own device has in this org, which signs the rename; none when this browser is not added there. */
  signerId: string | undefined
}

/** What renaming one device means, org by org: a device is one thing to the person, but each org lists it, and names it, on its own (docs/glossary.md, "Rename a device"). */
export interface RenamePlan {
  /** Every org that lists the device, in the order the node lists them. */
  orgs: readonly OrgRename[]
  /** The orgs the rename is sent to: this browser signs there, and the label there is not the new one. */
  signedIn: readonly OrgRename[]
  /** The orgs that keep the old name because this browser is not added there and cannot sign. */
  unsignedIn: readonly string[]
}

/** The label as the person typed it, without the spaces around it. */
export const labelOf = (typed: string): string => typed.trim()

/** Why a label cannot be sent, as the node would say it, or nothing when it can. */
export const labelProblem = (label: string): 'empty' | 'long' | undefined => {
  if (label.length === 0) return 'empty'
  return [...label].length > MAX_LABEL ? 'long' : undefined
}

export function renamePlanOf(list: DeviceList, devicePublicKey: string, ownPublicKey: string, label: string): RenamePlan {
  const orgs = list.orgs.flatMap((one): OrgRename[] => {
    const device = one.devices.find((candidate) => candidate.publicKey === devicePublicKey)
    if (device === undefined) return []
    return [{ org: one.org, deviceId: device.id, label: device.label, signerId: deviceIdIn(list, ownPublicKey, one.org) }]
  })
  const stillOld = orgs.filter((one) => one.label !== label)
  return {
    orgs,
    signedIn: stillOld.filter((one) => one.signerId !== undefined),
    unsignedIn: stillOld.filter((one) => one.signerId === undefined).map((one) => one.org),
  }
}

/** The labels the orgs give the device when they do not all give the same one: each label once, with the orgs that give it. Nothing when they agree. */
export function labelsApart(plan: RenamePlan): ReadonlyArray<{ label: string; orgs: readonly string[] }> {
  const labels = [...new Set(plan.orgs.map((one) => one.label))]
  if (labels.length < 2) return []
  return labels.map((label) => ({ label, orgs: plan.orgs.filter((one) => one.label === label).map((one) => one.org) }))
}

/** The change that gives a device (by its id in that org) a new label in one org. */
export const renameChangeFor = (org: string, account: string, deviceId: string, label: string, at: Date): DeviceChange => ({ org, account, op: 'rename', device: deviceId, label, at: timestampOf(at) })

/** What one rename did, org by org. */
export interface RenameOutcome {
  /** The orgs that now give the new label. */
  renamed: readonly string[]
  /** The orgs where the rename is held for the root key's node to sign. */
  held: readonly string[]
  /** The orgs where the node refused it or could not be asked, with what it said. */
  failed: ReadonlyArray<{ org: string; message: string }>
  /** The orgs where this browser cannot sign. */
  notSigned: readonly string[]
}

/** The orgs that still give the old label: where the rename is held, where it failed, and where this browser cannot sign. */
export const stillOldIn = (outcome: RenameOutcome): readonly string[] => [...outcome.held, ...outcome.failed.map((one) => one.org), ...outcome.notSigned]
