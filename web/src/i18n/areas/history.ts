// The words of the history area, loaded by the files that read them (see ../registry.ts).
import { history } from '../en/history'
import { history as jaHistory } from '../ja/history'
import { registerWords } from '../registry'

registerWords('history', { en: history, ja: jaHistory })
