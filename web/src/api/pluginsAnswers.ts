// The node's plugin list (`GET /api/plugins`) is read once, here, before the settings see it. What the screen draws of a plugin is its id, its name, what it
// reads, whether it is on, its keys by name and whether each is set, and the units it is attached to; the settings and the rules are the unit page's and
// are not read here. A plugin this client cannot read (a member missing, a value of another type) is left out and the others stay; a member it does not know is
// ignored. A list that is not a list fails the whole answer. `keys` left out means the node could not tell, never that the plugin has none, and stays left out.
import type { PluginEntry } from '../../../bindings/PluginEntry'
import type { PluginKey } from '../../../bindings/PluginKey'
import type { UnitOf } from '../../../bindings/UnitOf'
import { MalformedAnswer } from './malformedAnswer'

/** What the settings draw of an available plugin. */
export type ShownPlugin = Pick<PluginEntry, 'id' | 'label' | 'reads' | 'isOn' | 'keys' | 'attachedTo'>

type Raw = Record<string, unknown>

const isObject = (value: unknown): value is Raw => typeof value === 'object' && value !== null && !Array.isArray(value)
const isText = (value: unknown): value is string => typeof value === 'string' && value !== ''

function keyOf(raw: unknown): PluginKey | undefined {
  if (!isObject(raw) || !isText(raw.name) || typeof raw.isSet !== 'boolean') return undefined
  return { name: raw.name, isSet: raw.isSet }
}

function unitOf(raw: unknown): UnitOf | undefined {
  if (!isObject(raw) || !isText(raw.org) || !isText(raw.unit)) return undefined
  return { org: raw.org, unit: raw.unit }
}

/** Every item of a list read, or nothing when one of them is not: a list with one bad item is not shown in part. */
function everyOf<T>(raw: unknown, read: (item: unknown) => T | undefined): T[] | undefined {
  if (!Array.isArray(raw)) return undefined
  const items = raw.map(read)
  return items.every((item) => item !== undefined) ? (items as T[]) : undefined
}

/** One plugin as the settings draw it, or nothing when the client cannot read it. */
export function pluginOf(raw: unknown): ShownPlugin | undefined {
  if (!isObject(raw) || !isText(raw.id) || !isText(raw.label) || !isText(raw.reads) || typeof raw.isOn !== 'boolean') return undefined
  const attachedTo = everyOf(raw.attachedTo, unitOf)
  if (attachedTo === undefined) return undefined
  if (raw.keys === undefined) return { id: raw.id, label: raw.label, reads: raw.reads, isOn: raw.isOn, attachedTo }
  const keys = everyOf(raw.keys, keyOf)
  return keys === undefined ? undefined : { id: raw.id, label: raw.label, reads: raw.reads, isOn: raw.isOn, keys, attachedTo }
}

/** The node's list, with the plugins this client can read, in the node's order. */
export function readPlugins(raw: unknown): ShownPlugin[] {
  if (!isObject(raw) || !Array.isArray(raw.plugins)) throw new MalformedAnswer('plugin list')
  return raw.plugins.flatMap((entry) => {
    const plugin = pluginOf(entry)
    return plugin === undefined ? [] : [plugin]
  })
}

/** The answer of a switch: the plugin as it is now. One the client cannot read is a bad answer, since there is no list to leave it out of. */
export function readSwitched(raw: unknown): ShownPlugin {
  const plugin = pluginOf(raw)
  if (plugin === undefined) throw new MalformedAnswer('plugin')
  return plugin
}
