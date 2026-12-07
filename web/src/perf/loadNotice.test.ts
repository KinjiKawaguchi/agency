import { describe, expect, it } from 'vitest'
import { loadNotice } from './loadNotice'

const reading = {
  cold: { firstPaintMs: 190.4, firstDeskMs: 412.6, referenceMs: 192 },
  warm: { firstPaintMs: 60, firstDeskMs: 152, referenceMs: 152 },
}

describe('the notice of a load test run', () => {
  it('is a workflow notice of one line with every number of both loads, whole, and the percent of the reference work', () => {
    expect(loadNotice(reading)).toBe(
      '::notice title=Web client load::cold firstDeskMs=413 firstPaintMs=190 referenceMs=192 percentOfReference=215; warm firstDeskMs=152 firstPaintMs=60 referenceMs=152 percentOfReference=100',
    )
  })

  it('gives the percent of the unrounded numbers, so that it is the one the limit judges', () => {
    // 412.6 / 192 is 214.9 percent; the whole numbers 413 / 192 would be 215.1 and a rounded 412 / 192 214.6.
    expect(loadNotice({ ...reading, cold: { firstPaintMs: 1, firstDeskMs: 100.4, referenceMs: 100 } })).toContain('cold firstDeskMs=100 firstPaintMs=1 referenceMs=100 percentOfReference=100;')
    expect(loadNotice({ ...reading, cold: { firstPaintMs: 1, firstDeskMs: 100.6, referenceMs: 100 } })).toContain('firstDeskMs=101 firstPaintMs=1 referenceMs=100 percentOfReference=101;')
  })

  it('has no line break, so that a run reads as one annotation', () => {
    expect(loadNotice(reading)).not.toMatch(/[\r\n]/)
  })
})
