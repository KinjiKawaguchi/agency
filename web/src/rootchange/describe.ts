import type { Messages } from '../i18n/en'
import type { HeldChange } from './changes'

/** What a change does, in the page's words from its kind and fields; the node's English `what` for a kind that is not known or has lost a field, and a plain line when it has none either. */
export function describeChange(change: HeldChange, text: Messages['desk']['rootChanges']): string {
  const { kind, member, label, device } = change
  if (kind === 'addMember' && member !== undefined && label !== undefined) return text.addMember(label, member)
  if (kind === 'addDevice' && member !== undefined && label !== undefined) return text.addDevice(label, member)
  if (kind === 'removeDevice' && member !== undefined && device !== undefined) return text.removeDevice(device, member)
  if (kind === 'renameDevice' && member !== undefined && device !== undefined && label !== undefined) return text.renameDevice(device, label, member)
  return change.what ?? text.unknownChange
}
