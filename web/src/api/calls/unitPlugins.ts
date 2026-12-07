import type { OrgPlugins } from '../../../../bindings/OrgPlugins'
import type { PluginAttachInput } from '../../../../bindings/PluginAttachInput'
import type { PluginAttachment } from '../../../../bindings/PluginAttachment'
import type { UnitPlugins } from '../../../../bindings/UnitPlugins'
import type { Locale } from '../../i18n/locale'
import type { PluginSpec } from '../pluginSpecsAnswers'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export type { OrgAttachment } from '../../../../bindings/OrgAttachment'
export type { OrgPlugins } from '../../../../bindings/OrgPlugins'
export type { Panel } from '../../../../bindings/Panel'
export type { PanelRule } from '../../../../bindings/PanelRule'
export type { PluginAttachInput } from '../../../../bindings/PluginAttachInput'
export type { PluginAttachment } from '../../../../bindings/PluginAttachment'
export type { UnitPlugins } from '../../../../bindings/UnitPlugins'

export type { PluginSpec } from '../pluginSpecsAnswers'

export interface UnitPluginsCalls {
  /** The node's plugins with what the owner may set when attaching one (its rules and settings): the owner's alone. A node without the capability `plugins` is not asked. */
  pluginSpecs: () => Promise<PluginSpec[]>
  /** The panels of a unit: one for each plugin that is on and attached to it or to a unit above it, nearest first. The owner's alone; 404 for an org not written in units or a unit its definition does not name. A node without the capability `plugins` is not asked. */
  unitPlugins: (org: string, unit: string, lang: Locale) => Promise<UnitPlugins>
  /** The org's attachments, each with its panel's state, how many rules are broken and unknown, and `marked`, by which alone the org tree marks a unit. The owner's alone. */
  orgPlugins: (org: string) => Promise<OrgPlugins>
  /** Attaches a plugin to a unit, or replaces its attachment in the same write, and answers the attachment as the node keeps it. A plugin that has keys takes no settings here (400). */
  attachPlugin: (org: string, unit: string, plugin: string, input: PluginAttachInput) => Promise<PluginAttachment>
  /** Detaches a plugin from a unit: nothing is answered, also when it was not attached. */
  detachPlugin: (org: string, unit: string, plugin: string) => Promise<void>
}

// The readers are fetched with the page that draws a unit's plugins, not with the script every page loads.
export const unitPluginsCalls = ({ get, put, remove }: Transport): UnitPluginsCalls => ({
  pluginSpecs: async () => {
    const raw = await get<unknown>(at('GET /api/plugins'))
    return checked((await import('../pluginSpecsAnswers')).readPluginSpecs)(raw)
  },
  unitPlugins: async (org, unit, lang) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/units/{unit}/plugins', { org, unit }, { lang }))
    return checked((await import('../unitPluginsAnswers')).readUnitPlugins)(raw)
  },
  orgPlugins: async (org) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/plugins', { org }))
    return checked((await import('../unitPluginsAnswers')).readOrgPlugins)(raw)
  },
  attachPlugin: async (org, unit, plugin, input) => {
    const raw = await put<unknown>(at('PUT /api/orgs/{org}/units/{unit}/plugins/{plugin}', { org, unit, plugin }), input)
    return checked((await import('../unitPluginsAnswers')).readAttachment)(raw)
  },
  detachPlugin: async (org, unit, plugin) => {
    await remove(at('DELETE /api/orgs/{org}/units/{unit}/plugins/{plugin}', { org, unit, plugin }))
  },
})
