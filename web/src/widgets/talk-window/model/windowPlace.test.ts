import fc from 'fast-check'
import { DOCK_ZONE, EDGE, LEAST_HEIGHT, LEAST_WIDTH, MOST_WIDTH, OVER_BAR, WINDOW_HEIGHT, WINDOW_WIDTH, floatedFrom, isInDockZone, lowestBottom, placed, resizedFrom, type Edges } from './windowPlace'

const SCREEN = { width: 1280, height: 900 }

describe('where the window is drawn', () => {
  it('is at the bottom right, at the size it is drawn, where it was never moved', () => {
    expect(placed(null, null, SCREEN, 0)).toEqual({ right: EDGE, bottom: EDGE, width: WINDOW_WIDTH, height: WINDOW_HEIGHT })
  })

  it('is where it was let go', () => {
    expect(placed({ right: 300, bottom: 200 }, null, SCREEN, 0)).toMatchObject({ right: 300, bottom: 200 })
  })

  it('cannot leave the screen, on any side', () => {
    expect(placed({ right: -50, bottom: -50 }, null, SCREEN, 0)).toMatchObject({ right: 0, bottom: EDGE })
    expect(placed({ right: 5000, bottom: 5000 }, null, SCREEN, 0)).toMatchObject({ right: SCREEN.width - WINDOW_WIDTH, bottom: SCREEN.height - WINDOW_HEIGHT })
  })

  it('cannot go lower than the bar that sticks to the foot of the page: one moved onto it is pushed up over it', () => {
    expect(placed({ right: 100, bottom: 0 }, null, SCREEN, 56)).toMatchObject({ bottom: 56 + OVER_BAR })
    expect(placed(null, null, SCREEN, 56)).toMatchObject({ bottom: 56 + OVER_BAR })
    // A window already higher than that is left where it is.
    expect(placed({ right: 100, bottom: 300 }, null, SCREEN, 56)).toMatchObject({ bottom: 300 })
  })

  it('does not forget where it was moved to because a bar came: the kept place is drawn again where there is no bar', () => {
    const kept = { right: 100, bottom: 20 }
    expect(placed(kept, null, SCREEN, 56).bottom).toBe(56 + OVER_BAR)
    expect(placed(kept, null, SCREEN, 0).bottom).toBe(20)
  })

  it('is no taller than the room above the bar, and no shorter than it can be drawn', () => {
    const short = { width: 1280, height: 480 }
    expect(placed(null, null, short, 56).height).toBe(short.height - (56 + OVER_BAR) - EDGE)
    expect(placed(null, null, short, 56).height).toBeLessThan(WINDOW_HEIGHT)
    expect(placed(null, null, { width: 1280, height: 404 }, 56).height).toBe(LEAST_HEIGHT)
    expect(placed(null, null, { width: 1280, height: 300 }, 56)).toMatchObject({ height: 216, bottom: 68 })
  })

  it('stays whole on a screen narrower than it', () => {
    const narrow = { width: 300, height: 900 }
    const at = placed({ right: 50, bottom: 50 }, null, narrow, 0)
    expect(at.width).toBe(narrow.width - 2 * EDGE)
    expect(at.right).toBeLessThanOrEqual(narrow.width - at.width)
  })

  it('says the lowest bottom edge as the room over the bar, or the edge’s room with no bar', () => {
    expect(lowestBottom(0)).toBe(EDGE)
    expect(lowestBottom(56)).toBe(56 + OVER_BAR)
  })
})

describe('the size it was made', () => {
  it('is drawn as it was made, between the least and the most it can be made', () => {
    expect(placed(null, { width: 500, height: 600 }, SCREEN, 0)).toMatchObject({ width: 500, height: 600 })
    expect(placed(null, { width: 10, height: 10 }, SCREEN, 0)).toMatchObject({ width: LEAST_WIDTH, height: LEAST_HEIGHT })
    expect(placed(null, { width: 5000, height: 5000 }, SCREEN, 0)).toMatchObject({ width: MOST_WIDTH, height: SCREEN.height - 2 * EDGE })
  })

  it('is no taller than the room above the bar, and goes back to the size it was made when the bar goes', () => {
    const made = { width: 400, height: 890 }
    expect(placed(null, made, SCREEN, 56).height).toBe(SCREEN.height - (56 + OVER_BAR) - EDGE)
    expect(placed(null, made, SCREEN, 0).height).toBe(SCREEN.height - 2 * EDGE)
    expect(placed(null, { width: 400, height: 500 }, SCREEN, 0).height).toBe(500)
  })
})

const SIDE = {
  left: { left: true, right: false, top: false, bottom: false },
  right: { left: false, right: true, top: false, bottom: false },
  top: { left: false, right: false, top: true, bottom: false },
  bottom: { left: false, right: false, top: false, bottom: true },
  topLeft: { left: true, right: false, top: true, bottom: false },
} satisfies Record<string, Edges>

describe('making the window bigger or smaller by an edge', () => {
  const start = placed({ right: 100, bottom: 100 }, null, SCREEN, 0)

  it('moves the edge that is held with the pointer, and leaves the one across from it where it was', () => {
    expect(resizedFrom(start, SIDE.left, -60, 0, SCREEN, 0)).toEqual({ ...start, width: start.width + 60 })
    expect(resizedFrom(start, SIDE.top, 0, -50, SCREEN, 0)).toEqual({ ...start, height: start.height + 50 })
    expect(resizedFrom(start, SIDE.right, 40, 0, SCREEN, 0)).toEqual({ ...start, width: start.width + 40, right: start.right - 40 })
    expect(resizedFrom(start, SIDE.bottom, 0, 30, SCREEN, 0)).toEqual({ ...start, height: start.height + 30, bottom: start.bottom - 30 })
    expect(resizedFrom(start, SIDE.topLeft, -10, -20, SCREEN, 0)).toEqual({ ...start, width: start.width + 10, height: start.height + 20 })
  })

  it('stops at the least and the most it can be made, with the other edge still where it was', () => {
    expect(resizedFrom(start, SIDE.left, 900, 0, SCREEN, 0)).toEqual({ ...start, width: LEAST_WIDTH })
    expect(resizedFrom(start, SIDE.right, -900, 0, SCREEN, 0)).toEqual({ ...start, width: LEAST_WIDTH, right: start.right + start.width - LEAST_WIDTH })
    expect(resizedFrom(start, SIDE.left, -900, 0, SCREEN, 0)).toEqual({ ...start, width: MOST_WIDTH })
    expect(resizedFrom(start, SIDE.top, 0, 900, SCREEN, 0)).toEqual({ ...start, height: LEAST_HEIGHT })
  })

  it('stops at the side of the screen and at the bar at its foot', () => {
    const atCorner = placed({ right: 0, bottom: 300 }, null, SCREEN, 0)
    expect(resizedFrom(atCorner, SIDE.right, 200, 0, SCREEN, 0)).toEqual(atCorner)
    expect(resizedFrom(atCorner, SIDE.top, 0, -900, SCREEN, 0)).toMatchObject({ height: SCREEN.height - 300, bottom: 300 })
    const overBar = placed({ right: 100, bottom: 200 }, null, SCREEN, 56)
    expect(resizedFrom(overBar, SIDE.bottom, 0, 900, SCREEN, 56).bottom).toBe(56 + OVER_BAR)
  })

  it('never leaves the screen, never covers the bar, and is never smaller than the least nor bigger than the most, whatever is held and however far', () => {
    const edges = fc.record({ left: fc.boolean(), right: fc.boolean(), top: fc.boolean(), bottom: fc.boolean() }).filter((given) => !(given.left && given.right) && !(given.top && given.bottom))
    const screen = fc.record({ width: fc.integer({ min: 2 * LEAST_WIDTH, max: 3000 }), height: fc.integer({ min: 2 * (LEAST_HEIGHT + 100), max: 2000 }) })
    fc.assert(
      fc.property(screen, fc.integer({ min: 0, max: 80 }), edges, fc.integer({ min: -4000, max: 4000 }), fc.integer({ min: -4000, max: 4000 }), fc.nat(3000), fc.nat(2000), (viewport, reserved, held, dx, dy, right, bottom) => {
        const from = placed({ right, bottom }, null, viewport, reserved)
        const made = resizedFrom(from, held, dx, dy, viewport, reserved)
        expect(made.right).toBeGreaterThanOrEqual(0)
        expect(made.right + made.width).toBeLessThanOrEqual(viewport.width)
        expect(made.bottom).toBeGreaterThanOrEqual(lowestBottom(reserved))
        expect(made.bottom + made.height).toBeLessThanOrEqual(viewport.height)
        expect(made.width).toBeGreaterThanOrEqual(LEAST_WIDTH)
        expect(made.width).toBeLessThanOrEqual(MOST_WIDTH)
        expect(made.height).toBeGreaterThanOrEqual(LEAST_HEIGHT)
        // The edge that is not held stays where it was.
        if (!held.left && !held.right) expect(made.width).toBe(from.width)
        if (held.left) expect(made.right).toBe(from.right)
        if (held.top) expect(made.bottom).toBe(from.bottom)
      }),
    )
  })
})

describe('docking and floating by the head', () => {
  it('docks where the pointer is at the right edge of the screen, and not short of it', () => {
    expect(isInDockZone(SCREEN.width - 1, SCREEN)).toBe(true)
    expect(isInDockZone(SCREEN.width - DOCK_ZONE, SCREEN)).toBe(true)
    expect(isInDockZone(SCREEN.width - DOCK_ZONE - 1, SCREEN)).toBe(false)
  })

  it('floats a docked window under the pointer, as far along its head as the pointer was on the docked head', () => {
    const floating = placed(null, null, SCREEN, 0)
    // A head away from the screen's edge, so that nothing of the floating window is pushed back onto the screen.
    const docked = { left: 600, top: 0, width: 330 }
    const middle = floatedFrom(floating, docked.left + 165, docked, SCREEN, 0)
    expect(SCREEN.width - middle.right - middle.width / 2).toBe(docked.left + 165)
    expect(SCREEN.height - middle.bottom - middle.height).toBe(0)
    const left = floatedFrom(floating, docked.left, docked, SCREEN, 0)
    expect(SCREEN.width - left.right - left.width).toBe(docked.left)
  })
})
