import { chartOf } from './chart.ts'
import { failure, json, type MockFeature } from './feature.ts'

/** Where the targets of a unit and of the units below it stand by each unit's own numbers (`/api/orgs/{org}/units/{unit}/readings`): made-up figures for the `goals` chart. */
export interface UnitReadingsOptions {
  /** The node serves unit figures, and lists the capability. */
  unitReadings?: boolean
  /** The owner is reading, as for the outcomes routes: anyone else is refused. */
  outcomes?: boolean
}

const PATH = /^\/api\/orgs\/([^/]+)\/units\/([^/]+)\/readings$/

/** Numbers two weeks apart that end two days before the mock node's day. */
const DATES = ['2026-09-14', '2026-09-28', '2026-10-12', '2026-10-26', '2026-11-09', '2026-11-22'] as const
const known = (kpi: string, values: readonly number[], work: readonly object[] = []) => {
  const points = values.map((value, index) => ({ date: DATES[index] as string, value }))
  return { kpi, figure: 'known', first: points[0], latest: points.at(-1), points, work }
}

const SIGN_UP = {
  team: 'app',
  epic: 'app#12',
  epicTitle: 'Shorter sign-up',
  kpi: 'activation',
  shippedOn: '2026-10-05',
  state: 'ready',
  before: { date: '2026-10-04', value: 37.5 },
  after: { date: '2026-10-19', value: 40.8 },
  overlapping: ['app#10'],
}
// Finished in the same span as the one above, so neither can be told apart from the other.
const SESSIONS = { ...SIGN_UP, epic: 'app#10', epicTitle: 'Persistent sessions', shippedOn: '2026-10-09', before: { date: '2026-10-08', value: 38.2 }, after: { date: '2026-10-23', value: 41.6 }, overlapping: ['app#12'] }
const FIRST_RUN = { team: 'app', epic: 'app#19', epicTitle: 'A guide on the first run', kpi: 'activation', shippedOn: '2026-11-17', state: 'tooEarly', readableFrom: '2026-12-01', overlapping: [] }

/** What each unit of the `goals` chart that has a target says of it. */
const FIGURES: Readonly<Record<string, readonly object[]>> = {
  product: [
    { kpi: 'revenue', figure: 'notLinked', points: [], work: [] },
    known('activation', [44, 44.6, 45.1, 46, 46.4, 47.2], [SIGN_UP, SESSIONS, FIRST_RUN]),
  ],
  dev: [known('lead-time', [432000, 388800, 345600, 302400, 259200, 216000])],
  app: [known('activation', [36, 37.5, 39.2, 40.1, 41.2, 42], [SIGN_UP, SESSIONS, FIRST_RUN])],
}

/** The units at or below one, as the chart has them. */
function unitsFrom(org: string, unit: string): readonly string[] | undefined {
  const units = chartOf(org, 'goals')?.units
  if (units === undefined || !units.some((one) => one.id === unit)) return undefined
  const under = (id: string): string[] => [id, ...units.filter((one) => one.parent === id).flatMap((one) => under(one.id))]
  return under(unit)
}

/** The answer for a unit of an org: it and the units below it that have a target. Nothing for a unit the chart does not have. */
export function unitReadingsAt(org: string, unit: string) {
  const asked = unitsFrom(org, unit)
  if (asked === undefined) return undefined
  const units = asked.flatMap((one) => (FIGURES[one] === undefined ? [] : [{ unit: one, targets: FIGURES[one] }]))
  return { org, generatedAt: '2026-11-24T12:00:00Z', units }
}

export const unitReadingsFeature: MockFeature<UnitReadingsOptions, Pick<UnitReadingsOptions, 'unitReadings'>> = {
  capability: 'unitReadings',
  select: ({ unitReadings, outcomes }) =>
    unitReadings !== true
      ? undefined
      : (request, url) => {
          const matched = PATH.exec(url.pathname)
          if (matched === null || request.method !== 'GET') return undefined
          if (outcomes !== true) return failure(403, 'Only the owner reads these numbers.')
          const answer = unitReadingsAt(matched[1] ?? '', matched[2] ?? '')
          return answer === undefined ? failure(404, 'No such unit.') : json(answer)
        },
  isOwnerRoute: (pathname) => PATH.test(pathname),
  fromQuery: (query) => (query?.get('unitReadings') === '1' ? { unitReadings: true } : {}),
  toQuery: ({ unitReadings }) => (unitReadings === true ? [['unitReadings', '1']] : []),
}
