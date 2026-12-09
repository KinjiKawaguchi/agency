import sample from '../../../../../../testdata/progress.sample.json'
import { progressReport } from '../../../../mock/progress'
import { readOrgProgress } from './progressAnswers'

const answer = (change: (raw: Record<string, unknown>) => void = () => undefined): unknown => {
  const raw = structuredClone(sample) as unknown as Record<string, unknown>
  change(raw)
  return raw
}

describe('the progress answer as the status tab reads it', () => {
  it('reads the numbers of the sample the protocol pins', () => {
    const read = readOrgProgress(answer())
    expect(read).toMatchObject({ days: 14, firstDay: '2026-11-11', lastDay: '2026-11-24', merged: 6, reverts: 1, membersBusy: 3, costUsd: 13.3, utilization: 0.586 })
    expect(read.byDay.map((one) => one.merged)).toEqual([3, 3])
    expect(read.byTeam.map((one) => one.team)).toEqual(['app', 'docs'])
    expect(read.unavailable).toEqual([{ team: 'ops', reason: "the team's node could not be reached" }])
  })

  it('keeps the code of the reason when the node gives one, and leaves it out when there is none', () => {
    const read = readOrgProgress(answer((raw) => void (raw.unavailable = [{ team: 'ops', reason: 'down', code: 'notServed' }, { team: 'web', reason: 'the runtime reports no usage' }])))
    expect(read.unavailable).toEqual([{ team: 'ops', reason: 'down', code: 'notServed' }, { team: 'web', reason: 'the runtime reports no usage' }])
  })

  it('cuts the reason a team could not report, which its node wrote, at 200 characters', () => {
    const read = readOrgProgress(answer((raw) => void (raw.unavailable = [{ team: 'ops', reason: `${'because '.repeat(60)}end` }])))
    expect(read.unavailable).toEqual([{ team: 'ops', reason: `${'because '.repeat(25).trimEnd()}…` }])
  })

  it('leaves out a cost the node does not give, and a utilization it does not give, rather than making them 0', () => {
    const read = readOrgProgress(answer((raw) => {
      raw.ratios = {}
    }))
    expect(read.utilization).toBeUndefined()
    expect(read.byTeam.find((one) => one.team === 'docs')).not.toHaveProperty('costUsd')
  })

  it('keeps an org cost the node leaves out left out, a known cost of 0 as 0, and refuses a negative one', () => {
    expect(readOrgProgress(answer((raw) => void delete raw.costUsd))).not.toHaveProperty('costUsd')
    expect(readOrgProgress(answer((raw) => void (raw.costUsd = 0)))).toHaveProperty('costUsd', 0)
    expect(() => readOrgProgress(answer((raw) => void (raw.costUsd = -1)))).toThrow()
  })

  it.each([
    ['a negative count', (raw: Record<string, unknown>) => { (raw.merged as Record<string, number>).feat = -1 }],
    ['a fraction as a count', (raw: Record<string, unknown>) => { raw.reverts = 0.5 }],
    ['a team twice', (raw: Record<string, unknown>) => { raw.byTeam = [...(raw.byTeam as unknown[]), (raw.byTeam as unknown[])[0]] }],
    ['a day that is not a date', (raw: Record<string, unknown>) => { (raw.byDay as Record<string, unknown>[])[0]!.date = 'yesterday' }],
    ['a utilization over 1', (raw: Record<string, unknown>) => { (raw.ratios as Record<string, number>).utilization = 1.5 }],
    ['no members list', (raw: Record<string, unknown>) => { delete raw.members }],
  ])('refuses %s', (_name, change) => {
    expect(() => readOrgProgress(answer(change))).toThrow()
  })

  it.each([7, 14, 30])('reads what the mock node answers for %i days, which is what the screens are drawn against', (days) => {
    const read = readOrgProgress(JSON.parse(JSON.stringify(progressReport('acme', ['app', 'site'], days, new Date('2026-12-02T12:00:00Z'), undefined))))
    expect(read.days).toBe(days)
    expect(read.byTeam.map((one) => one.team)).toEqual(['app', 'site'])
  })
})
