import { Link } from '@tanstack/react-router'
import type { OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { SeatBadge } from './badges'
import { PlaceLine } from './place/PlaceLine'
import { SeatCircle } from './SeatCircle'
import { treeOf } from '../model/unitModel'
import './units.css'
import '@/i18n/areas/orgUnits'
import '@/i18n/areas/unitPerson'

interface SeatPageProps {
  org: string
  chart: OrgChart
  /** The unit the page was opened from, which "back" goes to on a phone. */
  unit: string | undefined
  seat: string
}

/** The page of a place that no one has taken: whose it is to be, and where it is in the org. It says what the chart gives and no more. */
export function SeatPage({ org, chart, unit, seat: id }: SeatPageProps) {
  const { t } = useI18n()
  const text = t.orgUnits.seat
  const seat = chart.seats?.find((one) => one.id === id)
  const from = chart.units.find((one) => one.id === unit)
  const back = (
    <Link className="unit-back" to="/org/{-$org}/{-$unit}" params={{ org, unit: from?.id }}>
      {t.unitPerson.back(from?.label ?? t.orgUnits.page.back)}
    </Link>
  )
  if (seat === undefined) {
    return (
      <div className="unit-page">
        {back}
        <div className="empty">
          <Icon name="person" />
          <strong>{text.notFound.title}</strong>
          <p className="muted">{text.notFound.text}</p>
        </div>
      </div>
    )
  }
  const way = seat.unit === undefined ? [] : treeOf(chart).pathOf(seat.unit)
  const place = way.at(-1)
  return (
    <div className="unit-page">
      {back}
      <header className="unit-head">
        <SeatCircle size={46} />
        <div className="unit-title">
          <h2>{seat.label}</h2>
          <PlaceLine org={chart.label} way={way.map((one) => one.label)} name={seat.label} />
        </div>
        <SeatBadge />
      </header>
      <p className="muted">{text.about}</p>
      <section className="unit-seat-where" aria-label={t.unitPerson.where.title}>
        <h3>{t.unitPerson.where.title}</h3>
        {place === undefined ? (
          <p className="muted">{text.noUnit}</p>
        ) : (
          <Link to="/org/{-$org}/{-$unit}" params={{ org, unit: place.id }}>
            {place.label}
          </Link>
        )}
      </section>
    </div>
  )
}
