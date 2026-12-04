import type { ShownPlugin } from '../pluginsAnswers'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export type { ShownPlugin } from '../pluginsAnswers'

export interface PluginsCalls {
  /** The plugins this node can run, on or off, in the node's order: the owner's alone (403 for anyone else). A node without the capability `plugins` is not asked. */
  plugins: () => Promise<ShownPlugin[]>
  /** Turns a plugin on or off, and answers it as it is then (also when it was so already); 404 for one that is no longer available. */
  switchPlugin: (plugin: string, isOn: boolean) => Promise<ShownPlugin>
}

// The readers are fetched with the settings row that opens them, not with the script every page loads.
export const pluginsCalls = ({ get, post }: Transport): PluginsCalls => ({
  plugins: async () => {
    const raw = await get<unknown>(at('GET /api/plugins'))
    return checked((await import('../pluginsAnswers')).readPlugins)(raw)
  },
  switchPlugin: async (plugin, isOn) => {
    const raw = await post<unknown>(isOn ? at('POST /api/plugins/{plugin}/on', { plugin }) : at('POST /api/plugins/{plugin}/off', { plugin }), undefined)
    return checked((await import('../pluginsAnswers')).readSwitched)(raw)
  },
})
