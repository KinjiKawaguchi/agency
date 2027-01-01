import type { KpiInfo, Reading } from '@/api/outcomesApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Info } from '@/shared/ui/info'
import { DoneMark } from '../../marks'
import { effectOf } from './figureModel'
import { formatGoalValue } from './format'
import { Moved } from './figureParts'
import '@/i18n/areas/unitFigures'
import '@/i18n/areas/outcomes'
import '@/i18n/areas/durationUnits'

function WorkRow({ kpi, work, team, titleOf }: { kpi: KpiInfo; work: Reading; team: string; titleOf: (epic: string) => string }) {
  const { t, fmt, locale } = useI18n()
  const show = (value: number) => formatGoalValue(value, kpi, locale, t.durationUnits)
  const { shippedOn } = work
  const effect = effectOf(work)
  return (
    <li className="unit-goal-effect">
      <span className="unit-goal-effect-what">
        <b>{work.epicTitle ?? work.epic}</b>
        <span className="muted">{shippedOn === undefined ? team : t.unitFigures.finished(team, fmt.shortDate(shippedOn))}</span>
      </span>
      {effect !== undefined && 'before' in effect ? (
        <span className="unit-goal-effect-how">
          {show(effect.before.value)}
          <span className="unit-goal-arrow"><Icon name="back" /></span>
          <b>{show(effect.after.value)}</b>
          <Moved kpi={kpi} from={effect.before.value} to={effect.after.value} />
          <Info label={t.unitFigures.workAboutLabel(work.epicTitle ?? work.epic)}>
            <p>{t.outcomes.readings.ready(show(effect.before.value), fmt.shortDate(effect.before.date), show(effect.after.value), fmt.shortDate(effect.after.date))}</p>
            {work.overlapping.length === 0 ? null : <p>{t.outcomes.readings.overlap(work.overlapping.map(titleOf).join(', '))}</p>}
          </Info>
        </span>
      ) : (
        <span className="unit-goal-effect-how muted">{effect === undefined ? t.unitFigures.unknown : t.unitFigures.readableFrom(fmt.shortDate(effect.knownOn))}</span>
      )}
    </li>
  )
}

/** The finished work that was aimed at this KPI, with the unit's numbers before and after it. It says nothing of why they moved. */
export function WorkEffects({ kpi, works, teamLabels }: { kpi: KpiInfo; works: readonly Reading[]; teamLabels: ReadonlyMap<string, string> }) {
  const { t } = useI18n()
  if (works.length === 0) return null
  // A piece of work that overlaps one of these is named by its title where it is among them, by its reference otherwise.
  const titles = new Map(works.map((one) => [one.epic, one.epicTitle ?? one.epic]))
  const titleOf = (epic: string) => titles.get(epic) ?? epic
  const ready = works.filter((work) => work.state === 'ready' && effectOf(work) !== undefined)
  const waiting = works.filter((work) => work.state === 'tooEarly' && effectOf(work) !== undefined)
  const row = (work: Reading) => <WorkRow key={`${work.team}/${work.epic}`} kpi={kpi} work={work} team={teamLabels.get(work.team) ?? work.team} titleOf={titleOf} />
  return (
    <>
      {ready.length === 0 ? null : (
        <section className="unit-goal-works" aria-label={t.unitFigures.works}>
          <div className="unit-goal-works-head">
            <DoneMark />
            <h5>{t.unitFigures.works}</h5>
            <Info label={t.unitFigures.worksAboutLabel}>{t.unitFigures.worksAbout}</Info>
          </div>
          <ul>{ready.map(row)}</ul>
        </section>
      )}
      {waiting.length === 0 ? null : <div className="unit-goal-works"><ul>{waiting.map(row)}</ul></div>}
    </>
  )
}
