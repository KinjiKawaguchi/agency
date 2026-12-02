import source from '../../../design/icons/icons.svg?raw'
import { spriteOf } from './sprite'

// The icon set (design/icons): one SVG file of `<symbol>`s, the one source of every client's icons. The web builds the symbols into one sprite (`IconSprite`) and draws an icon with `<use>`
// (`Icon`); nothing else of the client draws an icon. The build keeps in the script only the drawings of the symbols that are drawn (`web/vite/iconSprite.ts`); the tests read the whole file.

export { ICON_NAMES, NOT_ADOPTED, STATE_KINDS, TALK_ICON, iconId, stateId } from './names'
export type { IconName, StateKind } from './names'
export { drawingOf, drawnIds, idOf, spriteOf, symbolsOf } from './sprite'

/** What the script holds of the file: the whole file in a test, the drawings in the build. */
export const iconFile: string = source

/** The sprite of the app. */
export const builtSprite: string = spriteOf(source)
