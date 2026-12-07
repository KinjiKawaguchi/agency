// The mock node's plugins (`GET /api/plugins`, `POST /api/plugins/{plugin}/on` and `/off`), the owner's alone. The node's own sample (`testdata/plugins.sample.json`)
// is the list by default; a test gives its own entries, as raw JSON, to show what the settings make of an answer the client cannot read in full. A switch keeps
// its state between requests and answers the entry as it is then; an id the list does not hold is 404.
//
// The unit's side (`GET /api/orgs/{org}/units/{unit}/plugins`, `GET /api/orgs/{org}/plugins`, `PUT` and `DELETE` of an attachment) answers the panels and the attachments a test gives,
// as raw JSON, for any unit of any org of the account, or the node's sample. An attachment is taken for a plugin of the list and answered as the node answers it, with the defaults it
// gives (no settings, no limits, `onBroken` `[]`, an hour); the mock keeps it and does not make a panel of it.
import sample from '../../../../testdata/plugins.sample.json' with { type: 'json' }
import { failure, json, type FeatureContext, type MockFeature } from './feature.ts'
import { MAINTENANCE_ATTACHMENTS, MAINTENANCE_PANELS, MAINTENANCE_PLUGIN } from './pluginPanelsDemo.ts'

export interface PluginsOptions {
  /** A node that serves the plugins and lists the `plugins` capability: its sample, or the entries given. Otherwise the routes answer 404. */
  plugins?: 'sample' | readonly unknown[]
  /** The panels every unit answers with: the node's sample, a maintenance plugin's of fictional repositories, or the panels given. Without it a unit has none. */
  unitPanels?: 'sample' | 'maintenance' | readonly unknown[]
  /** The attachments the org answers with, `marked` and all: the node's sample, or the entries given. Without it the org has none. */
  orgAttachments?: 'sample' | 'maintenance' | readonly unknown[]
  /** The read of the list fails with this status (a node that is up and cannot answer, say). */
  pluginsFailWith?: number
  /** Every read of a unit's panels or of the org's attachments fails with this status. */
  unitPluginsFailWith?: number
  /** Every switch fails with this status. */
  pluginSwitchFailsWith?: number
}

const LIST = /^\/api\/plugins$/
const SWITCH = /^\/api\/plugins\/([^/]+)\/(on|off)$/
const UNIT_PANELS = /^\/api\/orgs\/([^/]+)\/units\/([^/]+)\/plugins$/
const ORG_ATTACHMENTS = /^\/api\/orgs\/([^/]+)\/plugins$/
const ATTACHMENT = /^\/api\/orgs\/([^/]+)\/units\/([^/]+)\/plugins\/([^/]+)$/

type Entry = Record<string, unknown>

const idOf = (entry: unknown): unknown => (typeof entry === 'object' && entry !== null ? (entry as Entry).id : undefined)

const ATTACH_MEMBERS: ReadonlySet<string> = new Set(['settings', 'limits', 'onBroken', 'everySeconds'])
const DEFAULT_EVERY_SECONDS = 3600

const isRecord = (value: unknown): value is Entry => typeof value === 'object' && value !== null && !Array.isArray(value)

export const pluginsFeature: MockFeature<PluginsOptions, PluginsOptions> = {
  capability: 'plugins',
  select: ({ plugins, unitPanels, orgAttachments, pluginsFailWith, pluginSwitchFailsWith, unitPluginsFailWith }) => {
    if (plugins === undefined) return undefined
    // The maintenance panels are those of a plugin the node lists too, one that can be attached with no setting typed.
    let entries: readonly unknown[] = plugins === 'sample' ? [...sample.list.plugins, ...(unitPanels === 'maintenance' ? [MAINTENANCE_PLUGIN] : [])] : plugins
    const panels: readonly unknown[] = unitPanels === undefined ? [] : unitPanels === 'sample' ? sample.unit.panels : unitPanels === 'maintenance' ? MAINTENANCE_PANELS : unitPanels
    const attachments: readonly unknown[] = orgAttachments === undefined ? [] : orgAttachments === 'sample' ? sample.org.attachments : orgAttachments === 'maintenance' ? MAINTENANCE_ATTACHMENTS : orgAttachments
    const unreadable = (): Response | undefined => (unitPluginsFailWith === undefined ? undefined : failure(unitPluginsFailWith, 'The plugins of the unit could not be read.'))

    /** An attachment as the node answers it: what the body gave, and the defaults it fills in. */
    const attach = async (request: Request, context: FeatureContext, org: string, unit: string, plugin: string): Promise<Response> => {
      const write = await context.readWrite(request)
      if (write instanceof Response) return write
      if (context.teamsOf(org) === undefined) return failure(404, 'No such org.')
      if (!entries.some((entry) => idOf(entry) === plugin)) return failure(404, 'No such plugin.')
      const body = write.body ?? {}
      if (!isRecord(body) || Object.keys(body).some((member) => !ATTACH_MEMBERS.has(member))) return failure(400, 'The attachment has a member it does not take.')
      return json({ org, unit, plugin, settings: body.settings ?? {}, limits: body.limits ?? [], onBroken: body.onBroken ?? [], everySeconds: body.everySeconds ?? DEFAULT_EVERY_SECONDS })
    }

    return async (request, url, context) => {
      if (request.method === 'GET' && LIST.test(url.pathname)) return pluginsFailWith === undefined ? json({ plugins: entries }) : failure(pluginsFailWith, 'The plugins could not be read.')
      const ofUnit = UNIT_PANELS.exec(url.pathname)
      if (request.method === 'GET' && ofUnit !== null) {
        const org = decodeURIComponent(ofUnit[1] ?? '')
        return unreadable() ?? (context.teamsOf(org) === undefined ? failure(404, 'No such org.') : json({ org, unit: decodeURIComponent(ofUnit[2] ?? ''), panels }))
      }
      const ofOrg = ORG_ATTACHMENTS.exec(url.pathname)
      if (request.method === 'GET' && ofOrg !== null) {
        const org = decodeURIComponent(ofOrg[1] ?? '')
        return unreadable() ?? (context.teamsOf(org) === undefined ? failure(404, 'No such org.') : json({ org, attachments }))
      }
      const attached = ATTACHMENT.exec(url.pathname)
      if (attached !== null && request.method === 'PUT') return attach(request, context, decodeURIComponent(attached[1] ?? ''), decodeURIComponent(attached[2] ?? ''), decodeURIComponent(attached[3] ?? ''))
      if (attached !== null && request.method === 'DELETE') {
        const write = await context.readWrite(request)
        return write instanceof Response ? write : new Response(null, { status: 204 })
      }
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
  isOwnerRoute: (pathname) => LIST.test(pathname) || SWITCH.test(pathname) || UNIT_PANELS.test(pathname) || ORG_ATTACHMENTS.test(pathname) || ATTACHMENT.test(pathname),
  // `plugins=1` lists the plugins; `pluginPanels=1` also gives every unit the sample's panels and the org the sample's attachments, for a screen to be looked at.
  fromQuery: (query) => {
    if (query?.get('plugins') !== '1') return {}
    const panels = query.get('pluginPanels')
    return { plugins: 'sample', ...(panels === '1' || panels === 'maintenance' ? { unitPanels: panels === '1' ? ('sample' as const) : ('maintenance' as const), orgAttachments: panels === '1' ? ('sample' as const) : ('maintenance' as const) } : {}) }
  },
  toQuery: ({ plugins, unitPanels }) => (plugins === 'sample' ? [['plugins', '1'] as [string, string], ...(unitPanels === 'sample' ? [['pluginPanels', '1'] as [string, string]] : unitPanels === 'maintenance' ? [['pluginPanels', 'maintenance'] as [string, string]] : [])] : []),
}
