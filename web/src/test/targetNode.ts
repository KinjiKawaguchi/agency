import sample from '../../../testdata/plugins.sample.json' with { type: 'json' }
import { createApiClient, type ApiClient } from '../api/client'
import type { Me, OrgChart, RootChangeRef } from '../api/clientApi'
import { chartOf } from '../mock/features/chart'
import type { MockNode } from '../mock/node'
import { createTestNode } from './testDevice'

type Target = { kpi: string; value: string; by: string }

/** The KPIs the org's definition lists: the goals chart's three, and one that no unit has a target for. */
const KPIS: readonly object[] = [
  { id: 'revenue', label: 'Monthly revenue', kind: 'business', unit: 'money', currency: 'JPY', goodWhen: 'higher' },
  { id: 'activation', label: 'Activation', kind: 'product', unit: 'percent', goodWhen: 'higher' },
  { id: 'lead-time', label: 'Lead time of a feature', kind: 'product', unit: 'seconds', goodWhen: 'lower' },
  { id: 'satisfaction', label: 'Satisfaction', kind: 'product', unit: 'ratio', goodWhen: 'higher' },
]
const WITHOUT_UNIT = { id: 'satisfaction', label: 'Satisfaction', kind: 'product', goodWhen: 'higher' }

export interface TargetNodeOptions {
  /** Whether the node lists `targetChanges`; it does by default. */
  capability?: boolean
  /** The viewer is a hosted member, not the owner. */
  guest?: boolean
  /** The org's root key is on another node, so this viewer is not the root's owner. */
  notRoot?: boolean
  /** `/api/me` is refused with this status. */
  meStatus?: number
  /** What the node answers a target change: held for the owner's signature (the default), signed at once, a refusal, or a failure of the connection. */
  answer?: 'held' | 'signed' | { status: number; error: string; code?: string } | Error
  /** What the definition lists as KPIs: the four of `KPIS` (the default), none, only Activation (which the unit has a target for), or four of which Satisfaction has no unit. */
  kpis?: 'none' | 'activation' | 'noUnit'
  /** The definition is not answered until this is. */
  definitionWait?: Promise<void>
  /** A change that waits already, as `/api/me` tells the owner (of any unit). */
  held?: readonly RootChangeRef[]
  /** After a target change, `/api/me` waits for this before it answers, or fails with this status: the window in which the page knows only what the node answered. */
  meAfterWrite?: Promise<void> | number
  /** The target changes wait for this before they are answered. */
  wait?: Promise<void>
  /** No unit has a signed target, so a unit's tab begins with none. */
  unset?: boolean
  /** The node lists `kpiSources`: one of the sample's KPIs takes its numbers from a plugin. With `unnamed`, the node serves no plugin list to name it by. */
  linked?: boolean | 'unnamed'
  /** The node serves plugins, and the read of a unit's answers (none, until `setPanels` says otherwise), fails, or is not answered until this is. */
  panels?: 'read' | 'unreadable' | Promise<void>
}

export interface Write {
  path: string
  body: unknown
  token: string | null
}

export interface TargetNode {
  node: MockNode
  client: ApiClient
  /** Every target change the page sent, in order. */
  writes: Write[]
  /** How many times the page read `/api/me`, the chart and the definition. */
  reads: { me: number; chart: number; definition: number; about: number }
  /** A change of app's target of a KPI that someone else asked for, which `/api/me` lists from now on. */
  hold: (kpi: string) => void
  /** What the next reads of a unit's plugins answer: the sample's rules, or a failure. */
  setPanels: (answer: 'rules' | 'failing') => void
  /** The owner rejects what is held, or lets it lapse: `/api/me` no longer lists it, and the chart is as it was. */
  drop: () => void
  /** The root key signs what is held: the chart now has it, and `/api/me` no longer lists it. */
  sign: () => void
  /** The targets of a unit as the chart answers them now. */
  targetsOf: (unit: string) => readonly Target[]
}

const TARGETS_PATH = /^\/api\/orgs\/([^/]+)\/units\/([^/]+)\/targets(\/clear)?$/

/**
 * A node that answers the owner's target changes as the protocol says (docs/protocol.md, "A target, from the owner's client"): `202` with a held change that
 * `/api/me` lists until the root key signs it, `200` when it signed at once, or a refusal. The chart shows only what is signed. The mock node does not take these
 * routes, so a test of the screen has its own.
 */
export function createTargetNode(options: TargetNodeOptions = {}): TargetNode {
  const node = createTestNode({ chart: 'goals', now: new Date('2026-11-24T12:00:00Z'), ...(options.linked === undefined || options.linked === false ? {} : { kpiSources: true, ...(options.linked === 'unnamed' ? {} : { plugins: 'sample' as const }) }), ...(options.guest === true ? { guest: { member: 'bob', label: 'Bob' } } : {}), ...(options.panels === undefined ? {} : { plugins: 'sample' as const, ...(options.panels === 'unreadable' ? { unitPluginsFailWith: 500 } : {}) }) })
  const writes: Write[] = []
  const reads = { me: 0, chart: 0, definition: 0, about: 0 }
  let held: readonly RootChangeRef[] = options.held ?? []
  let version = 1
  let panelsAnswer: 'rules' | 'failing' | undefined
  const signedTargets = new Map<string, readonly Target[]>((chartOf('acme', 'goals')?.units ?? []).map((unit) => [unit.id, options.unset === true ? [] : unit.targets ?? []]))
  const targetsOf = (unit: string): readonly Target[] => signedTargets.get(unit) ?? []
  const withChange = (unit: string, change: { kpi: string; value?: string; by?: string }): readonly Target[] => [
    ...targetsOf(unit).filter((one) => one.kpi !== change.kpi),
    ...(change.value === undefined || change.by === undefined ? [] : [{ kpi: change.kpi, value: change.value, by: change.by }]),
  ]
  const heldChange = (unit: string, body: { kpi: string; value?: string; by?: string }): RootChangeRef => ({
    id: `target-${held.length + 1}`, org: 'acme', kind: body.value === undefined ? 'clearTarget' : 'setTarget', member: 'alice', unit, kpi: body.kpi,
    ...(body.value === undefined ? {} : { value: body.value, by: body.by }), what: 'A change of a target', receivedAt: '2026-11-24T12:00:00Z',
  })
  const asked = async (request: Request, url: URL, [, , unit = '', isClear]: RegExpExecArray): Promise<Response> => {
    const body = (await request.json()) as { kpi: string; value?: string; by?: string }
    writes.push({ path: url.pathname, body, token: request.headers.get('x-agency-token') })
    await options.wait
    if (options.answer instanceof Error) throw options.answer
    if (typeof options.answer === 'object') return Response.json({ error: options.answer.error, ...(options.answer.code === undefined ? {} : { code: options.answer.code }) }, { status: options.answer.status })
    const change = isClear === undefined ? body : { kpi: body.kpi }
    if (options.answer === 'signed') {
      signedTargets.set(unit, withChange(unit, change))
      version += 1
      return Response.json({ org: 'acme', unit, version })
    }
    held = [...held, heldChange(unit, change)]
    return Response.json({ pending: `pending-${held.length}`, message: 'Approved here; it takes effect once the root key signs it.' }, { status: 202 })
  }
  const json = async <T>(request: Request): Promise<T> => (await node.handle(request)).json() as Promise<T>

  const handle = async (request: Request): Promise<Response> => {
    const url = new URL(request.url)
    const matched = TARGETS_PATH.exec(url.pathname)
    if (request.method === 'POST' && matched !== null) return asked(request, url, matched)
    if (request.method !== 'GET') return node.handle(request)
    if (url.pathname === '/api/orgs/acme/units/app/plugins') {
      if (typeof options.panels === 'object') await options.panels
      if (panelsAnswer === 'failing') return Response.json({ error: 'The plugins of the unit could not be read.' }, { status: 500 })
      if (panelsAnswer === 'rules') return Response.json({ org: 'acme', unit: 'app', panels: sample.unit.panels })
    }
    if (url.pathname === '/api/about') {
      reads.about += 1
      const about = await json<{ capabilities: string[] }>(request)
      return Response.json({ ...about, capabilities: options.capability === false ? about.capabilities : [...about.capabilities, 'targetChanges'] })
    }
    if (url.pathname === '/api/me') {
      reads.me += 1
      if (writes.length > 0 && typeof options.meAfterWrite === 'number') return Response.json({ error: 'identity unavailable' }, { status: options.meAfterWrite })
      if (writes.length > 0 && options.meAfterWrite !== undefined) await options.meAfterWrite
      if (options.meStatus !== undefined) return Response.json({ error: 'identity unavailable' }, { status: options.meStatus })
      const me = await json<Me>(request)
      return Response.json({ ...me, orgs: options.notRoot === true ? me.orgs.map((org) => ({ ...org, isRoot: false })) : me.orgs, ...(held.length === 0 ? {} : { rootChanges: held }) })
    }
    if (url.pathname === '/api/orgs/acme') {
      reads.definition += 1
      await options.definitionWait
      const kpis = options.kpis === 'none' ? [] : options.kpis === 'activation' ? KPIS.slice(1, 2) : options.kpis === 'noUnit' ? [...KPIS.slice(0, 3), WITHOUT_UNIT] : KPIS
      return Response.json({ ...(await json<object>(request)), kpis })
    }
    if (url.pathname === '/api/orgs/acme/chart') {
      reads.chart += 1
      const chart = await json<OrgChart>(request)
      return Response.json({ ...chart, units: chart.units.map(({ targets: _unsigned, ...unit }) => (targetsOf(unit.id).length === 0 ? unit : { ...unit, targets: targetsOf(unit.id) })) })
    }
    return node.handle(request)
  }

  const sign = (): void => {
    for (const change of held) signedTargets.set(change.unit ?? '', withChange(change.unit ?? '', { kpi: change.kpi ?? '', ...(change.value === undefined ? {} : { value: change.value, by: change.by }) }))
    held = []
    version += 1
  }

  const drop = (): void => { held = [] }

  const setPanels = (answer: 'rules' | 'failing'): void => { panelsAnswer = answer }

  const hold = (kpi: string): void => { held = [...held, heldChange('app', { kpi, value: '1', by: '2027-03-31' })] }

  return { node, client: createApiClient(handle), writes, reads, drop, sign, targetsOf, setPanels, hold }
}
