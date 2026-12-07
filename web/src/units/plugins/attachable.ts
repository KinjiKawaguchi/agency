import type { PluginSpec } from '../../api/calls/unitPlugins'

/** Whether the plugin is attached to the unit already. */
export const isAttachedTo = (plugin: PluginSpec, org: string, unit: string): boolean => plugin.attachedTo.some((one) => one.org === org && one.unit === unit)

/**
 * The plugins the add sheet lists: those that are on and that can be attached without the owner typing a setting, which is every plugin whose settings all have a default (a plugin with
 * none, as one with keys has none). A plugin that needs a setting typed is not listed, since this sheet has no field for it.
 */
export const attachableSpecs = (plugins: readonly PluginSpec[]): PluginSpec[] => plugins.filter((plugin) => plugin.isOn && plugin.settings.every((setting) => setting.default !== undefined))
