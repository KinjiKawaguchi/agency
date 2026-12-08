import type { TeamEvaluation as TeamNumbers } from '../api/evaluationApi'
import { useI18n } from '../i18n'
import { Columns } from './Columns'
import { DayTable } from './DayTable'
import { durationAxis, formatDuration } from '../trends/duration'
import { countMax, fillDays, hasMergesWithoutCost, niceMax, PULL_REQUEST_TYPES, rollingCostPerPullRequest, rollingMedian, allMerged, REVERT_COLOR, TYPE_COLORS } from '../trends/series'
import { ParticipantsSection } from './ParticipantsSection'
import { SummaryTiles } from './SummaryTiles'
import { HOUR_SECONDS } from '../trends/time'
import { TrendChart } from '../trends/TrendChart'
import '../i18n/areas/evaluation'
import '../i18n/areas/durationUnits'
import { ChartLegend } from '../shared/ChartLegend'

const TREND_DAYS = 7

/** How many pull requests without a team merged in the team's repositories, reverts included; 0 when the node lists none. */
const withoutTeamCount = (numbers: TeamNumbers): number =>
  (numbers.withoutTeam ?? [] /* stand-in-ok(optional): the node leaves the list out for a team that names no board field */).reduce((sum, repository) => sum + allMerged(repository), 0)

interface Props {
  label: string
  numbers: TeamNumbers
  days: number
}

/** One team's evaluation: the headline numbers, then each of them over the days. */
export function TeamEvaluation({ label, numbers, days }: Props) {
  const { t, fmt } = useI18n()
  const text = t.evaluation
  const rows = fillDays(numbers.byDay, days, numbers.until)
  const dates = rows.map((row) => row.date)
  const duration = (seconds: number): string => formatDuration(seconds, t.durationUnits)

  const mergedMax = countMax(Math.max(0, ...rows.map((row) => allMerged(row))))
  const prLead = rollingMedian(rows, (row) => row.prLeadSeconds, TREND_DAYS)
  const issueLead = rollingMedian(rows, (row) => row.issueLeadSeconds, TREND_DAYS)
  const leadAxis = durationAxis(Math.max(HOUR_SECONDS, ...prLead.map((value) => value ?? 0 /* stand-in-ok(scale): an axis maximum from the values that exist */), ...issueLead.map((value) => value ?? 0)), t.durationUnits)
  const redAxis = durationAxis(Math.max(HOUR_SECONDS, ...rows.map((row) => row.mainRedSeconds)), t.durationUnits)
  const revertsMax = countMax(Math.max(0, ...rows.map((row) => row.reverts)))
  const costPerPr = rollingCostPerPullRequest(rows, TREND_DAYS)
  const costMax = niceMax(Math.max(0, ...costPerPr.map((value) => value ?? 0 /* stand-in-ok(scale): an axis maximum from the values that exist */)))
  // With pull requests merged and no cost, the usage is not known: the words stand where the chart would be, which would read as a cost of 0.
  const isCostUnknown = hasMergesWithoutCost(rows)
  const money = (value: number): string => (value === 0 ? '$0' : fmt.money(value))

  return (
    <section className="ev-team">
      <h2 className="sub-head">{text.team(label)}</h2>
      {numbers.readAt === undefined ? null : <p className="muted ev-readat">{text.readAt(fmt.relative(numbers.readAt, t.time.justNow))}</p>}
      <SummaryTiles summary={numbers.summary} days={days} />
      {withoutTeamCount(numbers) === 0 ? null : <p className="muted ev-without-team">{text.withoutTeam.inTeam(withoutTeamCount(numbers))}</p>}

      <div className="card">
        <p className="card-head">
          <b>{text.charts.merged}</b> <span className="muted">{text.charts.mergedHint}</span>
        </p>
        <ChartLegend>
          {PULL_REQUEST_TYPES.map((type) => (
            <li key={type}>
              <i style={{ background: TYPE_COLORS[type] }} />
              {text.types[type]}
            </li>
          ))}
          <li>
            <i style={{ background: REVERT_COLOR }} />
            {text.types.revert}
          </li>
        </ChartLegend>
        <Columns
          label={text.charts.merged}
          max={mergedMax}
          format={fmt.integer}
          hasTotal
          describe={text.charts.dayMerged}
          columns={rows.map((row) => ({ date: row.date, segments: [...PULL_REQUEST_TYPES.map((type) => ({ key: type, label: text.types[type], color: TYPE_COLORS[type], value: row.merged[type] })), { key: 'revert', label: text.types.revert, color: REVERT_COLOR, value: row.reverts }] }))}
        />
      </div>

      <div className="ev-pair">
        <div className="card">
          <p className="card-head">
            <b>{text.charts.lead}</b> <span className="muted">{text.charts.leadHint}</span>
          </p>
          <ChartLegend>
            <li><i style={{ background: 'var(--series-1)' }} />{text.charts.prLead}</li>
            <li><i style={{ background: 'var(--series-2)' }} />{text.charts.issueLead}</li>
          </ChartLegend>
          <TrendChart
            dates={dates}
            max={leadAxis.max}
            format={leadAxis.format}
            label={text.charts.lead}
            noData={text.charts.noSamples}
            lines={[
              { key: 'pr', label: text.charts.prLead, color: 'var(--series-1)', values: prLead },
              { key: 'issue', label: text.charts.issueLead, color: 'var(--series-2)', values: issueLead },
            ]}
          />
        </div>
        <div className="card">
          <p className="card-head">
            <b>{text.charts.cost}</b> <span className="muted">{text.charts.costHint}</span>
          </p>
          {isCostUnknown ? (
            <p className="ev-cost-unknown">{text.charts.costUnknown}</p>
          ) : (
            <TrendChart dates={dates} max={costMax} format={money} label={text.charts.cost} noData={text.charts.noSamples} lines={[{ key: 'cost', label: text.charts.cost, color: 'var(--series-1)', values: costPerPr }]} />
          )}
        </div>
      </div>

      <div className="ev-pair">
        <div className="card">
          <p className="card-head">
            <b>{text.charts.red}</b>
          </p>
          <Columns
            label={text.charts.red}
            max={redAxis.max}
            format={redAxis.format}
            describe={(date, total) => `${date}: ${duration(total)}`}
            columns={rows.map((row) => ({ date: row.date, segments: [{ key: 'red', label: text.tiles.red, color: 'var(--series-1)', value: row.mainRedSeconds }] }))}
          />
        </div>
        <div className="card">
          <p className="card-head">
            <b>{text.charts.reverts}</b>
          </p>
          <Columns
            label={text.charts.reverts}
            max={revertsMax}
            format={fmt.integer}
            describe={(date, total) => `${date}: ${fmt.integer(total)}`}
            columns={rows.map((row) => ({ date: row.date, segments: [{ key: 'reverts', label: text.tiles.reverts, color: 'var(--series-1)', value: row.reverts }] }))}
          />
        </div>
      </div>

      <DayTable team={label} rows={rows} />
      {numbers.participants === undefined ? null : <ParticipantsSection participants={numbers.participants} unattributedMerged={numbers.unattributedMerged} />}
    </section>
  )
}
