// The mock node's plugins (`GET /api/plugins`, `POST /api/plugins/{plugin}/on` and `/off`), the owner's alone. The node's own sample (`testdata/plugins.sample.json`)
// is the list by default; a test gives its own entries, as raw JSON, to show what the settings make of an answer the client cannot read in full. A switch keeps
// its state between requests and answers the entry as it is then; an id the list does not hold is 404.
import sample from '../../../../testdata/plugins.sample.json' with { type: 'json' }
import { failure, json, type MockFeature } from './feature.ts'

export interface PluginsOptions {
  /** A node that serves the plugins and lists the `plugins` capability: its sample, or the entries given. Otherwise the routes answer 404. */
  plugins?: 'sample' | readonly unknown[]
  /** The read of the list fails with this status (a node that is up and cannot answer, say). */
  pluginsFailWith?: number
  /** Every switch fails with this status. */
  pluginSwitchFailsWith?: number
}

const LIST = /^\/api\/plugins$/
const SWITCH = /^\/api\/plugins\/([^/]+)\/(on|off)$/

type Entry = Record<string, unknown>

const idOf = (entry: unknown): unknown => (typeof entry === 'object' && entry !== null ? (entry as Entry).id : undefined)

export const pluginsFeature: MockFeature<PluginsOptions, PluginsOptions> = {
  capability: 'plugins',
  select: ({ plugins, pluginsFailWith, pluginSwitchFailsWith }) => {
    if (plugins === undefined) return undefined
    let entries: readonly unknown[] = plugins === 'sample' ? sample.list.plugins : plugins
    return async (request, url, context) => {
      if (request.method === 'GET' && LIST.test(url.pathname)) return pluginsFailWith === undefined ? json({ plugins: entries }) : failure(pluginsFailWith, 'The plugins could not be read.')
      const matched = SWITCH.exec(url.pathname)
      if (matched === null || request.method !== 'POST') return undefined
      const write = await context.readWrite(request)
      if (write instanceof Response) return write
      if (pluginSwitchFailsWith !== undefined) return failure(pluginSwitchFailsWith, 'The plugin could not be switched.')
      const id = decodeURIComponent(matched[1] ?? '')
      const found = entries.find((entry) => idOf(entry) === id)
      if (found === undefined) return failure(404, 'No such plugin.')
      const switched = { ...(found as Entry), isOn: matched[2] === 'on' }
      entries = entries.map((entry) => (entry === found ? switched : entry))
      return json(switched)
    }
  },
  isOwnerRoute: (pathname) => LIST.test(pathname) || SWITCH.test(pathname),
  fromQuery: (query) => (query?.get('plugins') === '1' ? { plugins: 'sample' } : {}),
  toQuery: ({ plugins }) => (plugins === 'sample' ? [['plugins', '1']] : []),
}
