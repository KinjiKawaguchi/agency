// The words of the sidebars' own controls, loaded by the files that read them (see ../registry.ts).
import { sidebars } from '../en/sidebars'
import { sidebars as jaSidebars } from '../ja/sidebars'
import { registerWords } from '../registry'

registerWords('sidebars', { en: sidebars, ja: jaSidebars })
