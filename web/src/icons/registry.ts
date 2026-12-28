// The icon set (design/icons): one SVG file of `<symbol>`s, the one source of every client's icons. The web builds the symbols into one sprite (`IconSprite`) and draws an icon with `<use>`
// (`Icon`); nothing else of the client draws an icon. The build keeps only the drawings of the symbols that are drawn (`web/vite/iconSprite.ts`); the tests of the set read the whole file.

export { FRAME_ICONS, ICON_NAMES, NOT_ADOPTED, STATE_KINDS, TALK_ICON, iconId, stateId } from './names'
export type { IconName, StateKind } from './names'
export { drawingOf, drawnIds, idOf, partsOf, spriteOf, symbolsOf } from './sprite'
