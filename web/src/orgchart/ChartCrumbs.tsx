import { Link } from '@tanstack/react-router'
import { useI18n } from '../i18n'
import type { ChartSearch } from './focus'
import '../i18n/areas/chart'
import './orgchart.css'

/** One step of the way from the top of the chart to the focused node. */
export interface Crumb {
  label: string
  /** Where the step leads; the last step is where the viewer is, and is not a link. */
  search: ChartSearch
}

/** The way back up: every step but the last is a link to that node focused. Said only when there is a way up (more than the step the viewer is on). */
export function ChartCrumbs({ crumbs }: { crumbs: readonly Crumb[] }) {
  const { t } = useI18n()
  if (crumbs.length < 2) return null
  return (
    <nav className="pc-crumbs" aria-label={t.chart.crumbs}>
      <ol>
        {crumbs.map((crumb, index) => (
          <li key={`${index}/${crumb.label}`}>
            {index === crumbs.length - 1 ? (
              <span aria-current="page">{crumb.label}</span>
            ) : (
              <Link to="/org" search={crumb.search}>{crumb.label}</Link>
            )}
          </li>
        ))}
      </ol>
    </nav>
  )
}
