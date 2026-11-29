import { Link } from '@tanstack/react-router'
import { useI18n } from '../i18n'
import '../i18n/areas/chart'
import './orgchart.css'

/** The team's own pages, said on the heading of the team the chart is focused on: where a click on its box does not go. */
export function TeamPages({ org, team }: { org: string; team: string }) {
  const { t } = useI18n()
  return (
    <nav className="pc-teampages" aria-label={t.chart.teamPages}>
      <Link to="/people">{t.nav.people}</Link>
      <Link to="/desk" search={{ team: `${org}/${team}` }}>{t.nav.desk}</Link>
      <Link to="/evaluation" search={{ org }}>{t.nav.evaluation}</Link>
    </nav>
  )
}
