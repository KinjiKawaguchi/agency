import sample from '../../../../testdata/client/tickets.json' with { type: 'json' }
import { failure, json, type MockFeature } from './feature.ts'

/**
 * How far each project moved in the last 24 hours (`GET /api/orgs/{org}/progress/projects`, the capability `projectProgress`), for the owner: the project of the
 * tickets the node serves (`tickets.json`), with progress items in three of the five windows, its last one 20 minutes before the node's time, and for the first one task that became done 3 to 5 hours before.
 */
export interface ProjectProgressOptions {
  /** A node that counts each project's progress (it lists `projectProgress`); otherwise the route answers 404. */
  projectProgress?: boolean
  /** A node that also counts each project's done tasks by window: the answer then has `doneCounts`; otherwise it has none, as the answer of an earlier release. The node's capability for it is not listed yet. */
  projectDoneWindows?: boolean
  /** Makes the progress call fail with this status. */
  projectProgressFailsWith?: number
}

const PATH = /^\/api\/orgs\/([^/]+)\/progress\/projects$/
const WINDOW_HOURS = [1, 3, 5, 12, 24]
const MINUTE_MS = 60_000

/** The node's answer at `now`: each epic of the sample with the same counts, its last item `20 + 90 × index` minutes before, and one task done in the third window for the first. */
export function projectsProgressAt(org: string, now: Date, hasDoneCounts = true): unknown {
  const team = sample.teams[0]
  const projects = (team?.epics ?? []).map((epic, index) => ({
    team: team?.team,
    project: epic.ref,
    counts: [2, 0, 1, 0, 3],
    doneIn24Hours: index === 0 ? 1 : 0,
    ...(hasDoneCounts ? { doneCounts: index === 0 ? [0, 0, 1, 0, 0] : [0, 0, 0, 0, 0] } : {}),
    lastAt: new Date(now.getTime() - (20 + 90 * index) * MINUTE_MS).toISOString(),
  }))
  return { org, generatedAt: now.toISOString(), windowHours: WINDOW_HOURS, projects, unavailable: [] }
}

export const projectProgressFeature: MockFeature<ProjectProgressOptions, ProjectProgressOptions> = {
  capability: ({ projectProgress }) => (projectProgress === true ? 'projectProgress' : undefined),
  select: (options) => {
    if (options.projectProgress !== true) return undefined
    return (request, url, context) => {
      const matched = PATH.exec(url.pathname)
      if (matched === null || request.method !== 'GET') return undefined
      if (options.projectProgressFailsWith !== undefined) return failure(options.projectProgressFailsWith, 'The progress could not be read.')
      const org = matched[1] ?? ''
      if (org !== sample.org) return failure(404, 'No such organization.')
      return json(projectsProgressAt(org, context.now, options.projectDoneWindows === true))
    }
  },
  isOwnerRoute: (pathname) => PATH.test(pathname),
  fromQuery: (query) => (query?.get('projectProgress') === '1' ? { projectProgress: true, ...(query.get('projectDoneWindows') === '1' ? { projectDoneWindows: true } : {}) } : {}),
  toQuery: ({ projectProgress, projectDoneWindows }) => [...(projectProgress === true ? [['projectProgress', '1']] : []), ...(projectDoneWindows === true ? [['projectDoneWindows', '1']] : [])] as [string, string][],
}
