// What a unit's plugins say, put into the few things a screen draws, and nothing else: the node decides (a panel's state, a rule's state, whether a unit is marked) and the page does not
// work any of it out again. A word the node sends that this page does not know is never drawn as the good one: an unknown panel state is "cannot be read", an unknown rule state is "unknown".
import type { OrgAttachment, OrgPlugins, Panel, PanelRule } from '../../api/calls/unitPlugins'

/** How a panel stands, with what it draws it by. `stale` is the last good answer: it carries its time and is never drawn as current. */
export type PanelStanding =
  | { kind: 'waiting' }
  | { kind: 'ok'; readAt: string | undefined }
  | { kind: 'stale'; readAt: string | undefined }
  | { kind: 'unreadable'; reason: UnreadableWord | undefined }

/** The reasons the node gives for a panel it cannot read: its own words, never a plugin's. */
export const UNREADABLE_REASONS = ['timedOut', 'failed', 'badAnswer', 'keyMissing', 'settingsChanged'] as const
export type UnreadableWord = (typeof UNREADABLE_REASONS)[number]

const reasonOf = (reason: string | undefined): UnreadableWord | undefined => UNREADABLE_REASONS.find((known) => known === reason)

export function standingOf(panel: Pick<Panel, 'state' | 'readAt' | 'reason'>): PanelStanding {
  switch (panel.state) {
    case 'waiting':
      return { kind: 'waiting' }
    case 'ok':
      return { kind: 'ok', readAt: panel.readAt }
    case 'stale':
      return { kind: 'stale', readAt: panel.readAt }
    default:
      return { kind: 'unreadable', reason: reasonOf(panel.reason) }
  }
}

/**
 * The parts a panel draws: those of a current answer, and those of the last good answer when it is stale (the panel says it is not current, with its time); none for one that is waiting
 * or cannot be read, whatever else the node sent. A `mock` is never a plugin's part (the node refuses it) and is left out here too.
 */
export function partsOf(panel: Pick<Panel, 'state' | 'parts'>): NonNullable<Panel['parts']> {
  const isAnswered = panel.state === 'ok' || panel.state === 'stale'
  // stand-in-ok(optional): a plugin that gave no parts has nothing to draw, and `parts` is read from an answer that has come
  return isAnswered ? (panel.parts ?? []).filter((part) => part.type !== 'mock') : []
}

/** How often the panel is read, in the unit that says it exactly: whole days, then whole hours, then whole minutes, and seconds for the rest. */
export function everyOf(seconds: number): { unit: 'seconds' | 'minutes' | 'hours' | 'days'; count: number } {
  if (seconds % 86_400 === 0) return { unit: 'days', count: seconds / 86_400 }
  if (seconds % 3_600 === 0) return { unit: 'hours', count: seconds / 3_600 }
  if (seconds % 60 === 0) return { unit: 'minutes', count: seconds / 60 }
  return { unit: 'seconds', count: seconds }
}

/** Whether the panel is attached to a unit above the one shown: the unit shows it as a reference. */
export const isReference = (panel: Pick<Panel, 'unit'>, unit: string): boolean => panel.unit !== unit

/** Where a rule stands as the unit's tab says it. Only the node's `ok` is kept: `unknown` is never kept, and nor is a word this page does not know. */
export type RuleStanding = 'kept' | 'broken' | 'off' | 'unknown'

export function ruleStandingOf(rule: Pick<PanelRule, 'state'>): RuleStanding {
  switch (rule.state) {
    case 'ok':
      return 'kept'
    case 'broken':
      return 'broken'
    case 'off':
      return 'off'
    default:
      return 'unknown'
  }
}

/** A rule to keep, with the plugin it is of and where that plugin is attached. */
export interface RuleToKeep {
  plugin: string
  pluginLabel: string
  /** The unit the plugin is attached to. */
  attachedTo: string
  isReference: boolean
  rule: PanelRule
  standing: RuleStanding
}

/** The rules of a unit's panels, in the node's order (the nearest attachment first, each plugin's rules as it lists them), apart from the targets of its KPIs. */
export function rulesToKeep(panels: readonly Panel[], unit: string): RuleToKeep[] {
  return panels.flatMap((panel) =>
    panel.rules.map((rule) => ({ plugin: panel.plugin, pluginLabel: panel.label, attachedTo: panel.unit, isReference: isReference(panel, unit), rule, standing: ruleStandingOf(rule) })),
  )
}

/** The units the org tree marks with "!": exactly those the node says `marked` for. A count of broken rules marks nothing, and a unit the node leaves `marked` out for is not marked. */
export function markedUnits(org: Pick<OrgPlugins, 'attachments'>): ReadonlySet<string> {
  return new Set(org.attachments.filter((attachment: OrgAttachment) => attachment.marked === true).map((attachment) => attachment.unit))
}
