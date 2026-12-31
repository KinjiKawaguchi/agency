// What a sheet that attaches a plugin to a unit needs of the node's plugin list (`GET /api/plugins`): the plugins that are on, and for each the rules it offers (a limit the owner may set) and
// the settings it takes. A plugin this client cannot read (a member missing, a value of another type, a rule or a setting it cannot read) fails the whole answer, as does a list that is not a list or names a plugin id twice. The words a plugin wrote are printable, as every label from outside is.
import type { PluginEntry } from '../../../bindings/PluginEntry'
import type { RuleSpec } from '../../../bindings/RuleSpec'
import type { SettingSpec } from '../../../bindings/SettingSpec'
import { printable } from '../shared/printable'
import { pluginOf, readWholeList, type ShownPlugin } from './pluginsAnswers'

/** A plugin as the attach sheets draw it: what the settings list draws, and what the owner may set when attaching. */
export type PluginSpec = ShownPlugin & Pick<PluginEntry, 'settings' | 'rules'> & { outputLabels?: readonly string[] }

type Raw = Record<string, unknown>

const isObject = (value: unknown): value is Raw => typeof value === 'object' && value !== null && !Array.isArray(value)
const isText = (value: unknown): value is string => typeof value === 'string' && value !== ''
const SETTING_KINDS: readonly unknown[] = ['text', 'integer', 'lines', 'url', 'choice']
const RULE_KINDS: readonly unknown[] = ['atMost', 'atLeast']
const RULE_UNITS: readonly unknown[] = ['count', 'percent', 'seconds', 'ratio']
// A decimal in the definition's one form, which is what a limit is sent as.
const DECIMAL = /^-?(?:0|[1-9]\d{0,14})(?:\.\d{0,5}[1-9])?$/

function ruleOf(raw: unknown): RuleSpec | undefined {
  if (!isObject(raw) || !isText(raw.id) || !isText(raw.label) || !isText(raw.measure)) return undefined
  if (!RULE_KINDS.includes(raw.kind) || !RULE_UNITS.includes(raw.unit)) return undefined
  if (raw.default !== undefined && !(typeof raw.default === 'string' && DECIMAL.test(raw.default))) return undefined
  const base = { id: raw.id, label: printable(raw.label), kind: raw.kind as RuleSpec['kind'], measure: raw.measure, unit: raw.unit as RuleSpec['unit'] }
  return raw.default === undefined ? base : { ...base, default: raw.default as string }
}

function settingOf(raw: unknown): SettingSpec | undefined {
  if (!isObject(raw) || !isText(raw.name) || !isText(raw.label) || !SETTING_KINDS.includes(raw.kind)) return undefined
  const base = { name: raw.name, label: printable(raw.label), kind: raw.kind as SettingSpec['kind'] }
  return raw.default === undefined ? base : { ...base, default: raw.default as SettingSpec['default'] }
}

function everyOf<T>(raw: unknown, read: (item: unknown) => T | undefined): T[] | undefined {
  if (!Array.isArray(raw)) return undefined
  const items = raw.map(read)
  return items.every((item) => item !== undefined) ? (items as T[]) : undefined
}

function specOf(raw: unknown): PluginSpec | undefined {
  const plugin = pluginOf(raw)
  if (plugin === undefined || !isObject(raw)) return undefined
  const rules = everyOf(raw.rules, ruleOf)
  const settings = everyOf(raw.settings, settingOf)
  if (rules === undefined || settings === undefined) return undefined
  const outputLabels = everyOf(raw.outputs, (one) => isObject(one) && isText(one.label) ? printable(one.label) : undefined)
  return { ...plugin, label: printable(plugin.label), reads: printable(plugin.reads), rules, settings, ...(outputLabels === undefined ? {} : { outputLabels }) }
}

/** The node's list in the node's order, every plugin read in full: a plugin the client cannot read, or an id named twice, fails the read. */
export const readPluginSpecs = (raw: unknown): PluginSpec[] => readWholeList(raw, specOf)
