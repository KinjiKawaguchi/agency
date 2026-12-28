import { fetchPageIcons, pageDrawings } from './pageIcons'

const DRAWING = '<symbol id="i-one"></symbol>'
const file = vi.hoisted(() => ({ drops: 0 }))

vi.mock('./pageDrawings', () => {
  if (file.drops > 0) {
    file.drops -= 1
    throw new Error('dropped')
  }
  return { drawings: '<symbol id="i-one"></symbol>' }
})

describe('the file of the drawings of the pages', () => {
  it('is asked for once more where a request drops, and by whoever asks next where both do', async () => {
    file.drops = 2
    await expect(fetchPageIcons()).rejects.toThrow()
    expect(pageDrawings()).toBe('')

    file.drops = 1
    await fetchPageIcons()
    expect(pageDrawings()).toBe(DRAWING)
    expect(file.drops).toBe(0)
  })
})
