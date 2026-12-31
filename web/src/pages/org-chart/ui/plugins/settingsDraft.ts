// The settings of a plugin on a unit change three things, how often it is read, the owner's limits of its rules (limitField.ts), and whether a broken rule marks the unit in the tree, and
// send the rest of the attachment back as the node gave it. A write of an attachment replaces it, so whatever is not sent goes back to its default: this file is where "nothing else is dropped" is decided, and it decides
// nothing else.
import type { OnBroken } from '../../../../../../bindings/OnBroken'
import type { RuleLimit } from '../../../../../../bindings/RuleLimit'
import type { Panel, PluginAttachInput } from '@/api/calls/unitPlugins'
import { isReference } from './panelRules'

/** The word of `onBroken` that marks the unit; the only one the settings change. */
export const MARK: OnBroken = 'mark'

/** The two intervals the owner's mock offers, in seconds. */
export const OFFERED_EVERY: readonly number[] = [3_600, 86_400]

/** What the owner has chosen, and what the attachment held when the settings were opened. */
export interface SettingsDraft {
  everySeconds: number
  marks: boolean
  held: { onBroken: OnBroken[]; limits: RuleLimit[]; settings: Panel['settings']; everySeconds: number }
}

/**
 * The draft of a panel, or nothing where the settings are not offered: a panel attached to a unit above (nothing below changes it), and one that did not give the attachment back (an
 * older node, or an attachment of which the node says nothing), since a save would then drop what it holds. `settings` is absent for a plugin with keys, which is no fault.
 */
export function draftOf(panel: Panel, unit: string): SettingsDraft | undefined {
  if (isReference(panel, unit) || panel.onBroken === undefined || panel.limits === undefined) return undefined
  const held = { onBroken: panel.onBroken, limits: panel.limits, settings: panel.settings, everySeconds: panel.everySeconds }
  return { everySeconds: panel.everySeconds, marks: panel.onBroken.includes(MARK), held }
}

/** The intervals to choose from: the two of the mock, and the current one besides when it is neither, so that a value set elsewhere is not lost by choosing. */
export function intervalsOf(draft: Pick<SettingsDraft, 'held'>): number[] {
  const current = draft.held.everySeconds
  return OFFERED_EVERY.includes(current) ? [...OFFERED_EVERY] : [...OFFERED_EVERY, current].toSorted((a, b) => a - b)
}

/**
 * The attachment to send: the interval, the limits and the mark chosen, and the rest as the node gave it back. A limit nobody touched is sent as stored, never as `rules[].limit` (the one in
 * force, which may be a rule's default and would turn every default into the owner's limit). Words of `onBroken` other than the mark are kept as they were.
 */
export function inputOf(draft: SettingsDraft, limits: readonly RuleLimit[] = draft.held.limits): PluginAttachInput {
  const others = draft.held.onBroken.filter((word) => word !== MARK)
  return {
    ...(draft.held.settings === undefined ? {} : { settings: draft.held.settings }),
    limits: [...limits],
    onBroken: [...(draft.marks ? [MARK] : []), ...others],
    everySeconds: draft.everySeconds,
  }
}

const same = (a: unknown, b: unknown): boolean => {
  if (a === b) return true
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null || Array.isArray(a) !== Array.isArray(b)) return false
  const left = Object.entries(a)
  return left.length === Object.keys(b).length && left.every(([key, value]) => same(value, (b as Record<string, unknown>)[key]))
}

/** Whether anything was chosen that the attachment does not hold already: without it there is nothing to save. */
export const isChosen = (draft: SettingsDraft, limits: readonly RuleLimit[]): boolean =>
  draft.everySeconds !== draft.held.everySeconds || draft.marks !== draft.held.onBroken.includes(MARK) || !same(limits, draft.held.limits)

/** Whether what the settings would send back is still what the node holds: the panel read again, against the one the settings were opened on. A save over a change made elsewhere drops it. */
export const isUnchanged = (opened: SettingsDraft, fresh: SettingsDraft | undefined): boolean => fresh !== undefined && same(opened.held, fresh.held)
