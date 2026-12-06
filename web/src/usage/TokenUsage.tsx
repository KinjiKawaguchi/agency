import { useQueryClient } from '@tanstack/react-query'
import { ApiError } from '../api/client'
import type { TokenUsage } from '../api/clientApi'
import { useApi } from '../api/context'
import { teamQuery } from '../api/queries'
import { usageQuery } from '../api/lazyQueries/usage'
import type { TeamView } from '../api/teamview'
import { failureText } from '../api/failure'
import { useI18n } from '../i18n'
import { IconButton } from '../icons/IconButton'
import { readAgain } from '../reading/readAgain'
import { completeOf, errorOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { Loading, Skeleton } from '../shared/Skeleton'
import { Legend, StackedColumns } from './StackedColumns'
import { columnsFor, seriesFor, totalsOf } from './usage'
import '../i18n/areas/costs'
import './usage.css'

function Tile({ label, value, note }: { label: string; value: string; note: string }) {
  return (
    <div className="tile">
      <span className="tile-label">{label}</span>
      <span className="tile-value">{value}</span>
      <span className="tile-note">{note}</span>
    </div>
  )
}

const PERIODS = [7, 14, 30] as const

/** Totals, cost by day, and a table by person, from one usage report. */
function TokenReport({ people, days, report }: { people: TeamView['people']; days: number; report: TokenUsage }) {
  const { t, fmt } = useI18n()
  const labelOf = (person: string): string => people.find((one) => one.id === person)?.label ?? person
  const series = seriesFor(report, people.map((one) => one.id), labelOf, t.costs.tokens.other)
  const totals = totalsOf(report)
  const { columns: text } = t.costs.tokens
  return (
    <>
      <div className="tiles">
        <Tile label={t.costs.tokens.total(days)} value={fmt.money(totals.costUsd)} note={t.costs.tokens.average(fmt.money(totals.perDay))} />
        <Tile label={t.costs.tokens.output} value={fmt.compact(totals.output)} note={t.costs.tokens.inputSide(fmt.compact(totals.inputSide))} />
        <Tile label={t.costs.tokens.cacheShare} value={fmt.percent(totals.cacheShare * 100)} note={t.costs.tokens.cacheNote} />
      </div>
      <div className="card">
        <p className="card-head">
          <b>{t.costs.tokens.byDay}</b> <span className="muted">{t.costs.tokens.byDayHint}</span>
        </p>
        <Legend series={series} />
        <StackedColumns columns={columnsFor(report, series)} series={series} />
      </div>
      <div className="card flush table-wrap pane-scroll">
        <table>
          <caption className="sr-only">{t.costs.tokens.byParticipant}</caption>
          <thead>
            <tr>
              <th scope="col">{text.participant}</th>
              <th scope="col" className="num">{text.cost}</th>
              <th scope="col" className="num">{text.output}</th>
              <th scope="col" className="num">{text.cacheRead}</th>
              <th scope="col" className="num">{text.inputWrite}</th>
            </tr>
          </thead>
          <tbody>
            {report.byPerson.map((entry) => (
              <tr key={entry.person}>
                <th scope="row">{labelOf(entry.person)}</th>
                <td className="num">{fmt.money(entry.costUsd)}</td>
                <td className="num">{fmt.compact(entry.tokens.output)}</td>
                <td className="num">{fmt.compact(entry.tokens.cacheRead)}</td>
                <td className="num">{fmt.compact(entry.tokens.input + entry.tokens.cacheWrite)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </>
  )
}

interface TokenSectionProps {
  org: string
  team: string
  /** The team's name as the chart gives it: the heading is drawn from it while the report is read. */
  label: string
  days: number
  onDaysChange: (days: number) => void
  /** The heading's level and the section's class: the costs page is a page, the budget tab a tab of one. */
  heading: 'h2' | 'h3'
  className?: string
}

/** What stands where the numbers will be while the report is read: the fixed words stay, the figures are bars. */
function Reading() {
  return (
    <Loading quiet>
      <Skeleton kind="short" />
      <Skeleton kind="box" />
    </Loading>
  )
}

/**
 * One team's token use under its heading. The node's word about THIS team is a line inside its section: 404 means the team's runtime does not report it, 503 (and any other failure) that
 * the node or runtime could not answer just now, with a button to read again. 403 means the viewer is not let read it, which is not said: the team has no section at all, and no figure
 * of the section stands for a whole.
 */
export function TokenSection({ org, team, label, days, onDaysChange, heading: Heading, className }: TokenSectionProps) {
  const { t } = useI18n()
  const api = useApi()
  const queryClient = useQueryClient()
  const usageOptions = usageQuery(api, org, team, days)
  const usage = useRead(usageOptions)
  const named = useRead(teamQuery(api, org, team))
  const failure = usage.status === 'unreadable' ? errorOf(usage.failures) : undefined
  const status = failure instanceof ApiError ? failure.status : undefined
  if (status === 403) return null
  const isUnavailable = status === 404
  const couldNotAnswer = status === 503
  const view = completeOf(named)
  const people = view?.status === 'ready' ? view.team.view.people : undefined
  // The names are waited for until the read of the team has ended, in an answer or a failure.
  const isNamed = people !== undefined || named.status !== 'loading'
  return (
    <section className={className}>
      <Heading className={Heading === 'h2' ? 'sub-head' : undefined}>{t.costs.tokens.title(label)}</Heading>
      {isUnavailable ? (
        <p className="empty">{t.costs.tokens.unavailable}</p>
      ) : (
        <>
          <div className="period" role="group" aria-label={t.costs.tokens.period}>
            {PERIODS.map((period) => (
              <button key={period} className={`btn small${period === days ? ' primary' : ''}`} type="button" aria-pressed={period === days} onClick={() => onDaysChange(period)}>
                {t.costs.tokens.days(period)}
              </button>
            ))}
            <span className="muted">{t.costs.tokens.estimate}</span>
          </div>
          {usage.status === 'complete' && isNamed ? (
            <TokenReport people={people ?? [] /* stand-in-ok(optional): the team's people, left out when its own view could not be read; the report's people then order the series */} days={days} report={usage.value} />
          ) : failure === undefined ? (
            <Reading />
          ) : (
            <p className="empty" role="alert">
              {couldNotAnswer ? t.costs.tokens.couldNotAnswer(failureText(t, failure)) : failureText(t, failure)}
              <IconButton icon="refresh" onClick={() => void readAgain(queryClient, usageOptions.queryKey)} />
            </p>
          )}
        </>
      )}
    </section>
  )
}
