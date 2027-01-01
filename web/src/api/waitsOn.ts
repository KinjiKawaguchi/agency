// What a message that waits is waiting for (docs/protocol.md, "Which part of the way is silent"): the part that has not answered, and since when.
// Anything a client cannot say is read as left out, which means that the node did not say: a part of a later release, or a time that is none.
import type { SilentPart } from '../../../bindings/SilentPart'

export interface ShownWait {
  part: Exclude<SilentPart, 'unknown'>
  since: string
}

const PARTS: readonly ShownWait['part'][] = ['teamNode', 'agent']

export function waitOf(value: unknown): ShownWait | undefined {
  if (typeof value !== 'object' || value === null) return undefined
  const { part: named, since } = value as Record<string, unknown>
  const part = PARTS.find((one) => one === named)
  return part === undefined || typeof since !== 'string' || Number.isNaN(Date.parse(since)) ? undefined : { part, since }
}
