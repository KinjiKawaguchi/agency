import type { OrgChart } from '../api/clientApi'
import type { Team } from '../api/teams'
import type { Loading, Mine } from '../org/tree'
import { summarize } from '../overview/summary'

/**
 * The requests that are the viewer's in the teams of an org, as the other charts say them: a number only once every team of the org has answered. A team
 * still being read makes it `loading`, and one that could not be read makes it `unknown`, since a sum of the teams that answered would pass for the whole.
 * The teams are the units of the chart that have a team: a team keeps its unit's id.
 */
export function mineOfOrg(chart: OrgChart, teams: readonly Team[], loading: Loading): Mine {
  const counts = chart.units
    .filter((unit) => unit.team !== undefined)
    .map((unit): Mine => {
      const found = teams.find((one) => one.view.org === chart.org && one.view.team === unit.id)
      if (found !== undefined) return summarize(found).mine
      return loading.has(`${chart.org}/${unit.id}`) ? 'loading' : 'unknown'
    })
  if (counts.includes('loading')) return 'loading'
  if (counts.includes('unknown')) return 'unknown'
  return counts.reduce<number>((sum, count) => sum + (typeof count === 'number' ? count : 0), 0)
}
