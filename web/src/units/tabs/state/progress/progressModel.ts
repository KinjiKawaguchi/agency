import type { OrgProgressRead } from './progressAnswers'

/** One team's row: its merges against the team with most, its cost when the node knows it, and the time its members waited for a reply. */
export interface TeamRow {
  team: string
  merged: number
  /** The share of the busiest team's merges, 0 to 100. */
  share: number
  costUsd: number | undefined
  /** The seconds the team's members waited for a reply, over the period; `undefined` when no member of the team reported. */
  waitingSeconds: number | undefined
}

/** The rows of the teams the node answered for, in the order of the org's definition, with the share each bar draws. */
export function teamRowsOf(progress: OrgProgressRead): TeamRow[] {
  const most = Math.max(0, ...progress.byTeam.map((one) => one.merged))
  return progress.byTeam.map((one) => {
    const reported = progress.members.filter((member) => member.team === one.team)
    return {
      team: one.team,
      merged: one.merged,
      share: most === 0 ? 0 : (one.merged / most) * 100,
      costUsd: one.costUsd,
      waitingSeconds: reported.length === 0 ? undefined : reported.reduce((sum, member) => sum + member.waitingSeconds, 0),
    }
  })
}

const DAY_MS = 86_400_000

/**
 * The days of the period, oldest first, each with its merges. The node leaves out a day with nothing in it ("days with nothing in them may be left out"), so a day of the
 * period that is not in its answer is a day with no merge: 0 here is the node's own word, and not a stand-in.
 */
export function daysOf(progress: OrgProgressRead): { date: string; merged: number; height: number }[] {
  const given = new Map(progress.byDay.map((one) => [one.date, one.merged]))
  const dates: string[] = []
  for (let at = Date.parse(progress.firstDay); at <= Date.parse(progress.lastDay) && dates.length < 366; at += DAY_MS) dates.push(new Date(at).toISOString().slice(0, 10))
  const mergedOn = (date: string): number => {
    const found = given.get(date)
    return found === undefined ? 0 : found
  }
  const days = dates.map((date) => ({ date, merged: mergedOn(date) }))
  const most = Math.max(0, ...days.map((one) => one.merged))
  return days.map((one) => ({ ...one, height: most === 0 ? 0 : (one.merged / most) * 100 }))
}
