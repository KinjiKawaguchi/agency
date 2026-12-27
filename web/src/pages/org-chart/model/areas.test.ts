import sample from '../../../../../testdata/orgchart.sample.json' with { type: 'json' }
import { readOrgChart } from '@/api/orgChartAnswers'
import { buildAreas, type Area } from './areas'

const chart = readOrgChart(sample)
const areas = buildAreas(chart)

const find = (id: string, from: Area = areas.root): Area | undefined => (from.id === id ? from : from.children.map((child) => find(id, child)).find((found) => found !== undefined))
const cardsOf = (id: string): string[] => (find(id)?.cards ?? []).map((card) => `${card.member.id}${card.isCopy ? ' (copy)' : ''}${card.role === undefined ? '' : ` as ${card.role}`}`)

describe('the areas of the sample chart', () => {
  it('nests the units as the node lists them, the org as the outermost area', () => {
    expect(areas.root.children.map((child) => child.id)).toEqual(['product'])
    expect(find('product')?.children.map((child) => child.id)).toEqual(['dev', 'studio', 'labs'])
    expect(find('dev')?.children.map((child) => child.id)).toEqual(['app', 'web'])
    expect(find('app')?.children.map((child) => child.id)).toEqual(['app-ios'])
  })

  it('draws the org’s head first in the org’s own area, then the people in no unit', () => {
    expect(cardsOf('')).toEqual(['alice (copy) as organization', 'erin'])
  })

  it('draws each unit’s head first, then whoever sits in it, in the order the node gave them', () => {
    expect(cardsOf('product')).toEqual(['alice as department'])
    expect(cardsOf('dev')).toEqual(['dev-lead as department'])
    expect(cardsOf('studio')).toEqual(['bob'])
    expect(cardsOf('app-ios')).toEqual([])
  })

  it('draws a head of several units in each of them: where they sit, and as a copy in the others, each with the role of that area', () => {
    expect(cardsOf('web')).toEqual(['dev-lead (copy) as team', 'carol'])
    const home = find('dev')?.cards[0]
    const copy = find('web')?.cards[0]
    expect(home?.headsCount).toBe(2)
    expect(copy?.headsCount).toBe(2)
    expect(copy?.sitsIn?.id).toBe('dev')
    expect(home?.sitsIn).toBeUndefined()
  })

  it('counts the org’s own headship among the ones a member heads', () => {
    expect(find('product')?.cards[0]?.headsCount).toBe(2)
    expect(find('app')?.cards[0]?.headsCount).toBe(1)
  })

  it('draws a line for each card that reports to someone, from where they sit to that manager’s card nearest above, and none from a copy', () => {
    expect(areas.links).toEqual(
      expect.arrayContaining([
        { reporter: '/erin', manager: '/alice' },
        { reporter: 'dev/dev-lead', manager: 'product/alice' },
        { reporter: 'app/app-lead', manager: 'dev/dev-lead' },
        { reporter: 'web/carol', manager: 'web/dev-lead' },
        { reporter: 'studio/bob', manager: 'product/alice' },
      ]),
    )
    expect(areas.links.some((link) => link.reporter === 'web/dev-lead' || link.reporter === '/alice')).toBe(false)
    expect(areas.links).toHaveLength(5)
  })

  it('folds only areas that have something inside them', () => {
    expect(areas.foldable).toEqual(expect.arrayContaining(['product', 'dev', 'app', 'web', 'studio']))
    expect(areas.foldable).not.toContain('app-ios')
    expect(areas.foldable).not.toContain('labs')
    expect(areas.foldable).not.toContain('')
  })
})
