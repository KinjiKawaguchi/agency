import { alsoHeads, unitsAbove, wayTo } from './chartWay'

const unit = (id: string, label: string, parent?: string) => ({ id, label, ...(parent === undefined ? {} : { parent }), holds: { people: 0, agents: 0 } })
const chart = { units: [unit('product', 'Product'), unit('dev', 'Development', 'product'), unit('app', 'App', 'dev')] }

describe('the way to a unit', () => {
  it('goes from the top of the chart down to the unit itself', () => {
    expect(wayTo(chart, 'app')?.map(({ id }) => id)).toEqual(['product', 'dev', 'app'])
    expect(wayTo(chart, 'web')).toBeUndefined()
  })
})

describe('the units above a team', () => {
  it('are given from the top of the chart down, without the team', () => {
    expect(unitsAbove(chart, 'app')).toEqual([
      { id: 'product', label: 'Product' },
      { id: 'dev', label: 'Development' },
    ])
  })

  it('are none for a team at the top', () => {
    expect(unitsAbove(chart, 'product')).toEqual([])
  })

  it('are not known for a team the chart does not have', () => {
    expect(unitsAbove(chart, 'web')).toBeUndefined()
  })

  it('are not known where the chart leads to a unit it does not have, or round in a circle', () => {
    expect(unitsAbove({ units: [unit('app', 'App', 'gone')] }, 'app')).toBeUndefined()
    expect(unitsAbove({ units: [unit('app', 'App', 'dev'), unit('dev', 'Development', 'app')] }, 'app')).toBeUndefined()
  })
})

describe('the units a member heads besides their own', () => {
  const member = { id: 'lead', label: 'Lead', kind: 'agent' as const, unit: 'app', heads: ['dev', 'app'] }

  it('are named, without the team and the unit they sit in', () => {
    expect(alsoHeads({ ...chart, members: [member] }, 'lead', 'app')).toEqual(['Development'])
  })

  it('are none for one the chart does not have', () => {
    expect(alsoHeads({ ...chart, members: [member] }, 'other', 'app')).toEqual([])
  })
})
