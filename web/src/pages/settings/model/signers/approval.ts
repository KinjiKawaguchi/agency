import type { DeviceList } from '@/api/clientApi'
import { orgsLacking } from '@/entities/device-key'

/** Who can approve a device that waits to be added, org by org. */
export interface Approval {
  /** Orgs in which the account already has a device: one of those approves it. */
  deviceOrgs: readonly string[]
  /** The labels of those devices, each once, in the order the node lists them. */
  deviceLabels: readonly string[]
  /** Orgs in which the account has no device yet: the first one is approved from a phone that can (`firstApproversOf`), or on the node's own machine. */
  nodeOrgs: readonly string[]
}

/** How the device with this key gets approved: from a device the account has in each org that has one; in each that has none, from a phone that can approve a first device or on the node's machine (docs/protocol.md, "Devices"). */
export function approvalOf(list: DeviceList, publicKey: string): Approval {
  const lacking = new Set(orgsLacking(list, publicKey))
  const held = list.orgs.filter((org) => lacking.has(org.org))
  const withDevices = held.filter((org) => org.devices.length > 0)
  return {
    deviceOrgs: withDevices.map((org) => org.org),
    deviceLabels: [...new Set(withDevices.flatMap((org) => org.devices.map((device) => device.label)))],
    nodeOrgs: held.filter((org) => org.devices.length === 0).map((org) => org.org),
  }
}

/**
 * The labels of the account's devices that can approve its first device in an org, each once (docs/protocol.md, "A first
 * device, from another org's device"): kept in hardware, and listed in an org whose root key this node holds. The home
 * node checks the same when the approval comes; this only says where to go, so a device it would refuse is never named.
 */
export function firstApproversOf(list: DeviceList, rootOrgs: readonly string[]): readonly string[] {
  const held = list.orgs.filter((org) => rootOrgs.includes(org.org))
  return [...new Set(held.flatMap((org) => org.devices.filter((device) => device.custody === 'hardware').map((device) => device.label)))]
}

/** The longest command the page prints. */
const MAX_COMMAND = 500

/**
 * The command that approves a device on the node's machine, as the node wrote it for itself: the full path of the
 * running binary, its data directory when that is not the default, and `device-add`. The node sends it only to its
 * owner (`DeviceList.node`), so it may be missing. It is shown as text, never run.
 */
export function nodeCommandOf(list: DeviceList): string | undefined {
  // The type says it is a string; the answer comes from the node, and what is printed is checked all the same.
  const command: unknown = list.node?.command
  // eslint-disable-next-line no-control-regex
  return typeof command === 'string' && command.trim() !== '' && command.length <= MAX_COMMAND && !/[\u0000-\u001f]/.test(command) ? command.trim() : undefined
}
