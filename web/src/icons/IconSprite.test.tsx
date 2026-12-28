import { act, render } from '@testing-library/react'
import { IconSprite } from './IconSprite'
import { FRAME_ICONS, iconId, ICON_NAMES, STATE_KINDS } from './names'
import { fetchPageIcons } from './pageIcons'

const drawn = () => [...document.querySelectorAll('svg.icon-sprite symbol')].map((one) => one.id)

describe('the sprite of the app', () => {
  it('has the icons of the frame from the start, and those of the pages once their file is here, in the same sprite', async () => {
    render(<IconSprite />)
    expect(drawn().sort()).toEqual(FRAME_ICONS.map(iconId).sort())
    await act(fetchPageIcons)
    expect(drawn()).toHaveLength(ICON_NAMES.length + STATE_KINDS.length)
    expect(document.querySelectorAll('svg.icon-sprite')).toHaveLength(1)
  })
})
