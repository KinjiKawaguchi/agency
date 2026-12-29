import { unitsAbove } from './wayTo'

const unit = (id: string, label: string, parent?: string) => ({ id, label, ...(parent === undefined ? {} : { parent }), holds: { people: 0, agents: 0 } })
const chart = { units: [unit('product', 'Product'), unit('dev', 'Development', 'product'), unit('app', 'App', 'dev')] }

describe('the units above a team', () => {
  it('are named from the top of the chart down, without the team', () => {
    expect(unitsAbove(chart, 'app')).toEqual(['Product', 'Development'])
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
