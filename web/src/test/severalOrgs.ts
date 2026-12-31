import { createApiClient } from '../api/client'
import type { Me, OrgChart } from '../api/clientApi'
import { renderApp } from './render'
import { createTestNode } from './testDevice'

interface Several {
  /** The organizations whose root key the viewer does not hold. */
  notMine?: readonly string[]
  /** Whether Lab has the very units and members of Acme, under the same ids. */
  hasSameIds?: boolean
  /** The organizations that have no unit and no member yet. */
  empty?: readonly string[]
  /** Paths the node refuses. */
  refused?: readonly string[]
  /** The organizations the account belongs to now; all of them if left out. */
  only?: () => readonly string[]
  path?: string
}

const from = (request: Request, path: string): Request => new Request(new URL(path, 'http://mock.local'), request)

/** The organization page of an account in Acme, Lab and Club, and what it asked the node of drafts, with the bodies it sent. */
export function showSeveral({ notMine = [], hasSameIds = false, empty = [], refused = [], only, path: at = '/org' }: Several = {}) {
  const node = createTestNode({ chart: 'sample', moreOrgs: true })
  const drafts: string[] = []
  const sent: { path: string; org: string }[] = []
  const client = createApiClient(async (request) => {
    const { pathname: path } = new URL(request.url, 'http://mock.local')
    if (path.includes('/draft')) drafts.push(`${request.method} ${path}`)
    if (path.includes('/draft') && request.method === 'POST') {
      sent.push({ path, org: (await request.clone().json() as { org: string }).org })
      return Response.json({ error: 'Not here.' }, { status: 409 })
    }
    if (refused.includes(path)) return Response.json({ error: 'Not for this account.' }, { status: 403 })
    if (path === '/api/me') {
      const me = await (await node.handle(request)).json() as Me
      const own = me.orgs.filter((one) => only === undefined || only().includes(one.id))
      return Response.json({ ...me, orgs: own.map((one) => ({ ...one, isRoot: !notMine.includes(one.id) })) })
    }
    if (empty.some((org) => path === `/api/orgs/${org}/chart`)) {
      const chart = await (await node.handle(request)).json() as OrgChart
      return Response.json({ ...chart, units: [], members: [], head: undefined, viewer: undefined })
    }
    if (hasSameIds && path === '/api/orgs/lab/chart') {
      const chart = await (await node.handle(from(request, '/api/orgs/acme/chart'))).json() as OrgChart
      return Response.json({ ...chart, org: 'lab', label: 'Lab' })
    }
    if (hasSameIds && path === '/api/orgs/lab/draft') {
      const base = await (await node.handle(from(request, '/api/orgs/acme/draft'))).json() as { definition: object }
      return Response.json({ ...base, definition: { ...base.definition, org: 'lab', label: 'Lab' } })
    }
    return node.handle(request)
  })
  return { ...renderApp({ path: at, node, client, enrolled: true }), drafts, sent }
}
