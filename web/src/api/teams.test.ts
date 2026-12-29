import { sampleTeamView } from './teamview'
import { answerKey, requestKey, toTeam, withoutDecided, wordsKey } from './teams'

describe('toTeam', () => {
  it('takes the viewer’s name from the snapshot', () => {
    expect(toTeam({ view: sampleTeamView, viewer: 'lead', mine: [], waitingOnViewer: [], source: { kind: 'local' } }).viewer).toBe('lead')
  })

  it('leaves the viewer absent when the node reports none, since the team does not address them', () => {
    const team = toTeam({ view: sampleTeamView, mine: [], waitingOnViewer: [], source: { kind: 'local' } })
    expect(team.viewer).toBeUndefined()
    expect(team.waitingOnViewer.size).toBe(0)
  })

  it('takes who waits on the viewer from the node, as a set of person ids', () => {
    expect(toTeam({ view: sampleTeamView, viewer: 'owner', mine: [], waitingOnViewer: ['backend'], source: { kind: 'local' } }).waitingOnViewer).toEqual(new Set(['backend']))
  })

  it('keeps where the copy came from', () => {
    const source = { kind: 'replica', fetchedAt: '2026-11-25T00:00:00Z', triedAt: '2026-11-25T00:01:00Z', error: 'refused' } as const
    expect(toTeam({ view: sampleTeamView, mine: [], waitingOnViewer: [], source }).source).toEqual(source)
  })
})

describe('withoutDecided, for words with no option picked', () => {
  const first = sampleTeamView.requests[0]
  if (first === undefined) throw new Error('The sample team has no request.')
  const teamWith = (options: (typeof first)['options']) => toTeam({ view: { ...sampleTeamView, requests: [{ ...first, options }] }, mine: [first.id], waitingOnViewer: [], source: { kind: 'local' } })
  const words = [wordsKey(requestKey(sampleTeamView, first)), wordsKey(answerKey(sampleTeamView, first.answerWith))]

  it.each(words)('takes off a request with no options, which they decide: %s', (key) => {
    expect(withoutDecided(teamWith([]), new Set([key])).view.requests).toEqual([])
  })

  it.each(words)('leaves a request with options, on which they are a comment: %s', (key) => {
    expect(withoutDecided(teamWith([{ key: 'a', text: 'Yes', isRecommended: false }]), new Set([key])).view.requests).toHaveLength(1)
  })
})
