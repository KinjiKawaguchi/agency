import { EDGE, LEAST_HEIGHT, OVER_BAR, WINDOW_HEIGHT, WINDOW_WIDTH, lowestBottom, placed } from './windowPlace'

const SCREEN = { width: 1280, height: 800 }

describe('where the window is drawn', () => {
  it('is at the bottom right, at the size it is drawn, where it was never moved', () => {
    expect(placed(null, SCREEN, 0)).toEqual({ right: EDGE, bottom: EDGE, width: WINDOW_WIDTH, height: WINDOW_HEIGHT })
  })

  it('is where it was let go', () => {
    expect(placed({ right: 300, bottom: 200 }, SCREEN, 0)).toMatchObject({ right: 300, bottom: 200 })
  })

  it('cannot leave the screen, on any side', () => {
    expect(placed({ right: -50, bottom: -50 }, SCREEN, 0)).toMatchObject({ right: 0, bottom: EDGE })
    expect(placed({ right: 5000, bottom: 5000 }, SCREEN, 0)).toMatchObject({ right: SCREEN.width - WINDOW_WIDTH, bottom: SCREEN.height - WINDOW_HEIGHT })
  })

  it('cannot go lower than the bar that sticks to the foot of the page: one moved onto it is pushed up over it', () => {
    expect(placed({ right: 100, bottom: 0 }, SCREEN, 56)).toMatchObject({ bottom: 56 + OVER_BAR })
    expect(placed(null, SCREEN, 56)).toMatchObject({ bottom: 56 + OVER_BAR })
    // A window already higher than that is left where it is.
    expect(placed({ right: 100, bottom: 300 }, SCREEN, 56)).toMatchObject({ bottom: 300 })
  })

  it('does not forget where it was moved to because a bar came: the kept place is drawn again where there is no bar', () => {
    const kept = { right: 100, bottom: 20 }
    expect(placed(kept, SCREEN, 56).bottom).toBe(56 + OVER_BAR)
    expect(placed(kept, SCREEN, 0).bottom).toBe(20)
  })

  it('is no taller than the room above the bar, and no shorter than it can be drawn', () => {
    const short = { width: 1280, height: 480 }
    expect(placed(null, short, 56).height).toBe(short.height - (56 + OVER_BAR) - EDGE)
    expect(placed(null, short, 56).height).toBeLessThan(WINDOW_HEIGHT)
    expect(placed(null, { width: 1280, height: 300 }, 56).height).toBe(LEAST_HEIGHT)
  })

  it('stays whole on a screen narrower than it', () => {
    const narrow = { width: 300, height: 800 }
    const at = placed({ right: 50, bottom: 50 }, narrow, 0)
    expect(at.width).toBe(narrow.width - 2 * EDGE)
    expect(at.right).toBeLessThanOrEqual(narrow.width - at.width)
  })

  it('says the lowest bottom edge as the room over the bar, or the edge’s room with no bar', () => {
    expect(lowestBottom(0)).toBe(EDGE)
    expect(lowestBottom(56)).toBe(56 + OVER_BAR)
  })
})
