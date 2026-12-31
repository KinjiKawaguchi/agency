import fc from 'fast-check'
import { KEY_STEP, firstState, parseSidebar, serializeSidebar, widestIn, widthByDrag, widthByKey, widthWithin, type SidebarSpec } from './sidebarState'

const LEFT: SidebarSpec = { name: 'inbox', side: 'left', initial: 224, min: 180, max: 420, canHide: false }
const RIGHT: SidebarSpec = { name: 'drawer', side: 'right', initial: 370, min: 280, max: 640, canHide: true }

describe('a sidebar kept by a browser that kept nothing', () => {
  it('is hidden if it can be, at its initial width', () => {
    expect(firstState(LEFT)).toEqual({ isHidden: false, width: 224 })
    expect(firstState(RIGHT)).toEqual({ isHidden: true, width: 370 })
    expect(parseSidebar(LEFT, null)).toEqual(firstState(LEFT))
  })
})

describe('a kept value', () => {
  it('is read back as it was written', () => {
    expect(parseSidebar(RIGHT, serializeSidebar({ isHidden: true, width: 300 }))).toEqual({ isHidden: true, width: 300 })
    expect(parseSidebar(RIGHT, serializeSidebar({ isHidden: false, width: 500 }))).toEqual({ isHidden: false, width: 500 })
    expect(parseSidebar(LEFT, serializeSidebar({ isHidden: false, width: 300 }))).toEqual({ isHidden: false, width: 300 })
  })

  it('that says hidden gives a sidebar that cannot be hidden its width alone', () => {
    expect(parseSidebar(LEFT, '{"hidden":true,"width":300}')).toEqual({ isHidden: false, width: 300 })
  })

  it('that cannot be read falls back to the first state, part by part', () => {
    expect(parseSidebar(LEFT, 'not json')).toEqual(firstState(LEFT))
    expect(parseSidebar(LEFT, '42')).toEqual(firstState(LEFT))
    expect(parseSidebar(LEFT, 'null')).toEqual(firstState(LEFT))
    expect(parseSidebar(LEFT, '{"hidden":"yes","width":"wide"}')).toEqual(firstState(LEFT))
    expect(parseSidebar(RIGHT, '{"hidden":false,"width":-5}')).toEqual({ isHidden: false, width: 370 })
    expect(parseSidebar(RIGHT, '{"width":400}')).toEqual({ isHidden: true, width: 400 })
  })

  it('whatever its text, is read without failing, as a state of a positive finite width', () => {
    fc.assert(
      fc.property(fc.oneof(fc.string(), fc.json()), (raw) => {
        const state = parseSidebar(LEFT, raw)
        expect(typeof state.isHidden).toBe('boolean')
        expect(Number.isFinite(state.width) && state.width > 0).toBe(true)
      }),
    )
  })
})

describe('the width of a sidebar in a window', () => {
  it('is at most the share of the window, and never less than its least', () => {
    expect(widestIn(LEFT, 2000)).toBe(420)
    expect(widestIn(LEFT, 800)).toBe(320)
    expect(widestIn(LEFT, 300)).toBe(180)
  })

  it('out of the range is brought into it', () => {
    expect(widthWithin(LEFT, 9000, 2000)).toBe(420)
    expect(widthWithin(LEFT, 10, 2000)).toBe(180)
    expect(widthWithin(LEFT, 400, 800)).toBe(320)
    expect(widthWithin(LEFT, Number.NaN, 2000)).toBe(224)
    expect(widthWithin(LEFT, 250.6, 2000)).toBe(251)
  })

  it('is always within the range, whatever is asked in whatever window', () => {
    fc.assert(
      fc.property(fc.double(), fc.integer({ min: 0, max: 10000 }), (asked, windowWidth) => {
        const width = widthWithin(LEFT, asked, windowWidth)
        expect(width).toBeGreaterThanOrEqual(LEFT.min)
        expect(width).toBeLessThanOrEqual(widestIn(LEFT, windowWidth))
        expect(Number.isInteger(width)).toBe(true)
      }),
    )
  })
})

describe('the keys on the edge', () => {
  it('widen a left sidebar with the right arrow and narrow it with the left one', () => {
    expect(widthByKey(LEFT, 224, 'ArrowRight', 2000)).toBe(224 + KEY_STEP)
    expect(widthByKey(LEFT, 224, 'ArrowLeft', 2000)).toBe(224 - KEY_STEP)
  })

  it('widen a right sidebar with the left arrow and narrow it with the right one', () => {
    expect(widthByKey(RIGHT, 370, 'ArrowLeft', 2000)).toBe(370 + KEY_STEP)
    expect(widthByKey(RIGHT, 370, 'ArrowRight', 2000)).toBe(370 - KEY_STEP)
  })

  it('take it to its least with Home and its most in the window with End, and stop at the ends', () => {
    expect(widthByKey(LEFT, 300, 'Home', 2000)).toBe(180)
    expect(widthByKey(LEFT, 300, 'End', 800)).toBe(320)
    expect(widthByKey(LEFT, 180, 'ArrowLeft', 2000)).toBe(180)
    expect(widthByKey(LEFT, 420, 'ArrowRight', 2000)).toBe(420)
  })

  it('do nothing for another key', () => {
    expect(widthByKey(LEFT, 300, 'a', 2000)).toBeUndefined()
    expect(widthByKey(LEFT, 300, 'Enter', 2000)).toBeUndefined()
  })
})

describe('dragging the edge', () => {
  it('rightward widens a left sidebar and narrows a right one, by as far as it moved', () => {
    expect(widthByDrag(LEFT, 224, 50, 2000)).toBe(274)
    expect(widthByDrag(RIGHT, 370, 50, 2000)).toBe(320)
    expect(widthByDrag(RIGHT, 370, -50, 2000)).toBe(420)
  })

  it('stops at the ends of the range', () => {
    expect(widthByDrag(LEFT, 224, 5000, 2000)).toBe(420)
    expect(widthByDrag(LEFT, 224, -5000, 2000)).toBe(180)
  })
})
