// What a unit's plugins are, as the node answers them: a panel for each plugin attached to the unit or to a unit above it (`GET /api/orgs/<org>/units/<unit>/plugins`), the org's attachments with
// the one word that marks a unit in the tree (`GET /api/orgs/<org>/plugins`), and an attachment as the owner's write answers it. They are read once, here, so that no screen indexes into what
// is not there: a member the type says is there must be, and be what the type says. The words of a closed set (a panel's state, a rule's kind) are only checked to be text: a node newer than
// the page may say one the page does not know, and `panelRules.ts` says what the page does with it. A figure is the plugin's: `measure` and `limit` are kept as the node's text, never turned
// into a number, and one that is left out stays left out. The words a plugin wrote (its name, what it reads, a rule's label) are printable, as every label from outside is.
import type { Beyond } from '../../../bindings/Beyond'
import type { OnBroken } from '../../../bindings/OnBroken'
import type { OrgAttachment } from '../../../bindings/OrgAttachment'
import type { OrgPlugins } from '../../../bindings/OrgPlugins'
import type { Panel } from '../../../bindings/Panel'
import type { PanelRule } from '../../../bindings/PanelRule'
import type { PanelState } from '../../../bindings/PanelState'
import type { Part } from '../../../bindings/Part'
import type { PluginAttachment } from '../../../bindings/PluginAttachment'
import type { RuleKind } from '../../../bindings/RuleKind'
import type { RuleLimit } from '../../../bindings/RuleLimit'
import type { RuleState } from '../../../bindings/RuleState'
import type { RuleUnit } from '../../../bindings/RuleUnit'
import type { SettingValue } from '../../../bindings/SettingValue'
import type { UnitPlugins } from '../../../bindings/UnitPlugins'
import type { UnreadableReason } from '../../../bindings/UnreadableReason'
import { printable } from '../shared/printable'
import { anything, count, dict, flag, list, maybe, obj, reading, text, word } from './shape'

/** The names of the items beyond a rule's limit, with how many there are in all: the node's, at most ten names. */
const beyondShape = obj<Beyond>({ count, items: list(text) })

const ruleShape = obj<PanelRule>({
  rule: text,
  label: text,
  kind: word<RuleKind>(),
  unit: word<RuleUnit>(),
  state: word<RuleState>(),
  measure: maybe(text),
  limit: maybe(text),
  beyond: maybe(beyondShape),
})

const panelShape = obj<Panel>({
  plugin: text,
  label: text,
  reads: text,
  unit: text,
  everySeconds: count,
  state: word<PanelState>(),
  reason: maybe(word<UnreadableReason>()),
  readAt: maybe(text),
  // The parts are drawn by the inbox's explanation, which keeps only what it can draw of each.
  parts: maybe(list(anything<Part>())),
  rules: list(ruleShape),
  // What a save of the unit's own attachment sends back: only on the panel of the unit's own attachment, and `settings` not for a plugin with keys.
  onBroken: maybe(list(word<OnBroken>())),
  limits: maybe(list(obj<RuleLimit>({ rule: text, limit: text }))),
  settings: maybe(dict(anything<SettingValue>())),
})

const checkedPanels = reading<UnitPlugins>(obj<UnitPlugins>({ org: text, unit: text, panels: list(panelShape) }), 'unit plugins')

const printableBeyond = (beyond: Beyond): Beyond => ({ ...beyond, items: beyond.items.map(printable) })

const printableRule = (rule: PanelRule): PanelRule => ({ ...rule, label: printable(rule.label), ...(rule.beyond === undefined ? {} : { beyond: printableBeyond(rule.beyond) }) })

/** A unit's panels, nearest first as the node gives them. */
export function readUnitPlugins(raw: unknown): UnitPlugins {
  const read = checkedPanels(raw)
  return { ...read, panels: read.panels.map((panel) => ({ ...panel, label: printable(panel.label), reads: printable(panel.reads), rules: panel.rules.map(printableRule) })) }
}

const checkedOrg = reading<OrgPlugins>(
  obj<OrgPlugins>({
    org: text,
    attachments: list(obj<OrgAttachment>({ unit: text, plugin: text, state: word<PanelState>(), broken: count, unknown: count, marked: maybe(flag) })),
  }),
  'org plugins',
)

/** The org's attachments. `marked` is the node's word and the only thing that marks a unit: it is kept as the node gave it, left out when it left it out. */
export const readOrgPlugins = (raw: unknown): OrgPlugins => checkedOrg(raw)

const checkedAttachment = reading<PluginAttachment>(
  obj<PluginAttachment>({
    org: text,
    unit: text,
    plugin: text,
    settings: dict(anything<SettingValue>()),
    limits: list(obj<PluginAttachment['limits'][number]>({ rule: text, limit: text })),
    onBroken: list(word<OnBroken>()),
    everySeconds: count,
  }),
  'plugin attachment',
)

/** The attachment as the node keeps it, which is what a write answers. */
export const readAttachment = (raw: unknown): PluginAttachment => checkedAttachment(raw)
