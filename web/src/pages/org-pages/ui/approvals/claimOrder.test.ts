import { WAITING_CLAIM } from '@/mock/features/members'
import { byOrg, cardsOf } from './claimOrder'

const claim = (seat: string, pairingCode = '1111-2222-3333', org = 'acme') => ({ ...WAITING_CLAIM, id: `${org}.${seat}`, org, seat, pairingCode })
const [dan, eve, fay] = [claim('dan'), claim('eve'), claim('fay')]
const said = (cards: ReturnType<typeof cardsOf>) => cards.map(({ claim: one, isGone }) => `${one.seat} ${one.pairingCode.slice(0, 4)}${isGone ? ' gone' : ''}`)

describe('the cards of those who wait, after the node was read again', () => {
  it('keep their order and their place when one is gone, and take one that came at the end', () => {
    expect(said(cardsOf([dan, eve], [fay, eve]))).toEqual(['dan 1111 gone', 'eve 1111', 'fay 1111'])
  })

  it('never change the code of a card: a claim of a newer link is another one', () => {
    expect(said(cardsOf([dan, eve], [claim('dan', '4444-5555-6666'), eve]))).toEqual(['dan 1111 gone', 'eve 1111', 'dan 4444'])
  })

  it('say of a claim what the node says now', () => {
    expect(cardsOf([dan], [{ ...dan, screenPrompt: 'up' }])).toEqual([{ claim: { ...dan, screenPrompt: 'up' }, isGone: false }])
  })

  it('stand under their org, and one that comes later begins a part of its own at the end', () => {
    const inLab = claim('gus', undefined, 'lab')
    const parts = byOrg(cardsOf([dan, inLab], [dan, inLab, eve]))
    expect(parts.map(({ org, cards }) => [org, ...said(cards)])).toEqual([['acme', 'dan 1111'], ['lab', 'gus 1111'], ['acme', 'eve 1111']])
    expect(byOrg(cardsOf([dan, eve], [dan, eve]))).toHaveLength(1)
  })
})
