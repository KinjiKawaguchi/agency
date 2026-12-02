import { Link } from '@tanstack/react-router'
import { useMemo } from 'react'
import type { OrgChart } from '../../api/clientApi'
import { useI18n } from '../../i18n'
import { useActivityStream } from '../../live/useActivityStream'
import { Face } from '../../people/Face'
import { TalkToOrgAgent } from '../../talk/TalkTo'
import { teamsUnder } from '../subtree'
import { useAgentStates } from '../useAgentStates'
import { Line } from '../tabs/state/FlowFeed'
import { RECENT_WINDOW_MS, recentOf } from './recent'
import '../tabs/state/state.css'
import './person.css'
import '../../i18n/areas/orgUnits'
import '../../i18n/areas/unitPerson'
import '../../i18n/areas/unitState'
import '../../i18n/areas/talk'

interface Props {
  org: string
  chart: OrgChart
  /** The unit the page was opened from, which "back" goes to. */
  unit: string | undefined
  member: string
}

const unitLink = (org: string, unit: string | undefined) => ({ to: '/units/{-$unit}', params: { unit }, search: { org } }) as const

/**
 * The page of a person or an agent, opened from the unit tree: what they are doing now (the state the team gives, and the one line of its runtime), their recent
 * activity, and the units they are in. What only an agent has, the state and the events by its runtime name, a person does not get (the node gives no join for
 * a person), and the page says so rather than showing a state it has no way to know.
 */
export function PersonPage({ org, chart, unit, member: id }: Props) {
  const { t, fmt } = useI18n()
  const text = t.unitPerson
  const member = chart.members.find((one) => one.id === id)
  const sitsIn = member?.unit
  const teams = useMemo(() => (sitsIn === undefined ? [] : teamsUnder(chart, sitsIn)), [chart, sitsIn])
  const stream = useActivityStream(teams, RECENT_WINDOW_MS)
  const { readings, isLoading } = useAgentStates(org)
  const back = unit === undefined ? undefined : chart.units.find((one) => one.id === unit)
  if (member === undefined) {
    return (
      <div className="person-page">
        <Link className="unit-back person-back" {...unitLink(org, unit)}>
          {text.back(back?.label ?? t.orgUnits.page.back)}
        </Link>
        <div className="empty">
          <strong>{text.notFound.title}</strong>
          <p className="muted">{text.notFound.text}</p>
        </div>
      </div>
    )
  }
  const isAgent = member.kind === 'agent'
  const reading = readings.get(member.id)
  const names = new Set(reading?.names ?? []) // stand-in-ok(optional): an agent the teams do not name has no names to match, and so no events
  const recent = recentOf(stream.events, names, new Set(), Date.now())
  const labels = new Map(teams.map((team) => [`${team.org}/${team.team}`, team.label]))
  const places = chart.units.filter((one) => one.id === member.unit || member.heads.includes(one.id))
  return (
    <div className="person-page">
      <Link className="unit-back person-back" {...unitLink(org, unit)}>
        {text.back(back?.label ?? t.orgUnits.page.back)}
      </Link>
      <header className="person-head">
        <Face label={member.label} kind={isAgent ? 'agent' : 'human'} size="lg" />
        <div className="person-head-text">
          <h2>
            {member.label}
            {isAgent ? <TalkToOrgAgent org={org} member={member.id} className="unit-talk" /> : null}
          </h2>
          <p className="muted">
            {isAgent ? text.kinds.agent : text.kinds.person}
            {reading === undefined || reading.state === 'unknown' ? null : ` · ${t.talk.states[reading.state]}${reading.since === undefined ? '' : ` ${t.unitState.agents.since(fmt.clock(reading.since))}`}`}
          </p>
          {reading === undefined || reading.note === '' ? null : <p className="muted">{reading.note}</p>}
        </div>
      </header>
      <section className="person-now" aria-label={text.now.title}>
        <div className="us-head">
          <h3>{text.now.title}</h3>
          <span className="us-live">
            <i aria-hidden="true" />
            {text.now.live}
          </span>
        </div>
        {!isAgent ? (
          <p className="muted">{text.now.human}</p>
        ) : reading === undefined && !isLoading ? (
          <p className="muted">{text.now.unreadable}</p>
        ) : null}
        <div className="us-col">
          <div className="us-h">{text.recent.title}</div>
          {recent.length === 0 ? (
            stream.pending.length === 0 && isAgent ? <p className="muted">{text.recent.empty}</p> : null
          ) : (
            <ol className="us-feed">
              {recent.map(({ org: eventOrg, team, event }) => (
                <li key={`${eventOrg}/${team}/${event.id}`} className="us-row">
                  <time className="muted us-time" dateTime={event.at}>
                    {fmt.clock(event.at)}
                  </time>
                  <div className="us-body">
                    {labels.size > 1 ? <span className="us-tag">{labels.get(`${eventOrg}/${team}`) ?? team}</span> : null}
                    <Line event={event} />
                  </div>
                </li>
              ))}
            </ol>
          )}
        </div>
      </section>
      {places.length === 0 ? null : (
        <section className="person-where">
          <div className="us-h">{text.where.title}</div>
          {places.map((place) => {
            const isMain = place.id === member.unit
            const tags = [places.length > 1 ? (isMain ? text.where.main : text.where.also) : '', place.head === member.id ? text.where.head : ''].filter((tag) => tag !== '')
            return (
              <div key={place.id} className="person-place">
                <Link {...unitLink(org, place.id)} params={{ unit: place.id }}>
                  {place.label}
                </Link>
                <span className="muted">{tags.join(' · ')}</span>
              </div>
            )
          })}
        </section>
      )}
    </div>
  )
}
