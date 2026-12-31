import { placeBy } from './PutOff'

const page = { width: 1000, height: 800 }

describe('where the menu stands', () => {
  it('is under its button, their right edges in line', () => {
    expect(placeBy({ right: 600, top: 20, bottom: 56 }, page)).toEqual({ inset: '64px auto auto 360px' })
  })

  it('is over a button at the foot of the window', () => {
    expect(placeBy({ right: 600, top: 700, bottom: 736 }, page)).toEqual({ inset: 'auto auto 108px 360px' })
  })

  it('stays under where there is still less room over it', () => {
    expect(placeBy({ right: 600, top: 40, bottom: 76 }, { width: 1000, height: 200 })).toEqual({ inset: '84px auto auto 360px' })
  })

  it('never goes past an edge', () => {
    expect(placeBy({ right: 100, top: 20, bottom: 56 }, page)).toEqual({ inset: '64px auto auto 8px' })
    expect(placeBy({ right: 999, top: 20, bottom: 56 }, page)).toEqual({ inset: '64px auto auto 752px' })
  })
})
