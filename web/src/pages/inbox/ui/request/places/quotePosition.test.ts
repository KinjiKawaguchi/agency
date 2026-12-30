import { quotePosition } from './quotePosition'

const frame = { width: 300, height: 200 }
const button = { width: 100, height: 32 }
const box = { id: 'cost', left: 20, top: 30, width: 240, height: 140 }

it('puts the button under the end of the selection when it fits', () => {
  expect(quotePosition({ left: 76, bottom: 90 }, box, frame, button)).toEqual({ left: 76, top: 98 })
})

it('keeps every edge of the button inside the section', () => {
  expect(quotePosition({ left: -1e9, bottom: -1e9 }, box, frame, button)).toEqual({ left: 20, top: 30 })
  expect(quotePosition({ left: 1e9, bottom: 1e9 }, box, frame, button)).toEqual({ left: 160, top: 138 })
})

it('keeps every edge of the button within the frame viewport where the section extends past it', () => {
  const clipped = { ...box, left: -20, top: -40, width: 400, height: 300 }
  expect(quotePosition({ left: -1e9, bottom: -1e9 }, clipped, frame, button)).toEqual({ left: 0, top: 0 })
  expect(quotePosition({ left: 1e9, bottom: 1e9 }, clipped, frame, button)).toEqual({ left: 200, top: 168 })
})

it('offers no button when the whole control will not fit in the visible section', () => {
  expect(quotePosition({ left: 30, bottom: 50 }, { ...box, width: 99 }, frame, button)).toBeUndefined()
  expect(quotePosition({ left: 30, bottom: 50 }, { ...box, top: 180 }, frame, button)).toBeUndefined()
})
