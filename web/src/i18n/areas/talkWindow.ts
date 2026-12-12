// The words of the talk window, loaded by the files that read them (see ../registry.ts).
import { talkWindow } from '../en/talkWindow'
import { talkWindow as jaTalkWindow } from '../ja/talkWindow'
import { registerWords } from '../registry'

registerWords('talkWindow', { en: talkWindow, ja: jaTalkWindow })
