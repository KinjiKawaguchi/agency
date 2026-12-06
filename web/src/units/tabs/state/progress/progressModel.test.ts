import type { OrgProgressRead } from './progressAnswers'
import { daysOf, teamRowsOf } from './progressModel'

const base: OrgProgressRead = { days: 5, firstDay: '2026-11-20', lastDay: '2026-11-24', merged: 10, reverts: 0, byDay: [], byTeam: [], members: [], membersBusy: 0, costUsd: 0, unavailable: [] }

describe('the days of the period', () => {
  it('has every day of the period, and a day the node left out is a day with no merge', () => {
    const days = daysOf({ ...base, byDay: [{ date: '2026-11-21', merged: 4 }, { date: '2026-11-24', merged: 2 }] })
    expect(days.map((day) => [day.date, day.merged])).toEqual([['2026-11-20', 0], ['2026-11-21', 4], ['2026-11-22', 0], ['2026-11-23', 0], ['2026-11-24', 2]])
    expect(days.map((day) => day.height)).toEqual([0, 100, 0, 0, 50])
  })

  it('draws no height when nothing was merged in the whole period', () => {
    expect(daysOf(base).every((day) => day.height === 0)).toBe(true)
  })
})

describe('the rows of the teams', () => {
  const progress: OrgProgressRead = {
    ...base,
    byTeam: [{ team: 'app', merged: 24, costUsd: 270 }, { team: 'site', merged: 12 }, { team: 'docs', merged: 0, costUsd: 0 }],
    members: [{ team: 'app', waitingSeconds: 3600 }, { team: 'app', waitingSeconds: 7200 }, { team: 'docs', waitingSeconds: 0 }],
  }

  it('sets each team against the one with most merges', () => {
    expect(teamRowsOf(progress).map((row) => [row.team, row.share])).toEqual([['app', 100], ['site', 50], ['docs', 0]])
  })

  it('adds up the time the members of a team waited, and says nothing for a team none of whose members reported', () => {
    expect(teamRowsOf(progress).map((row) => row.waitingSeconds)).toEqual([10800, undefined, 0])
  })

  it('keeps a cost the node did not give as none, and a cost of 0 as 0', () => {
    expect(teamRowsOf(progress).map((row) => row.costUsd)).toEqual([270, undefined, 0])
  })
})
