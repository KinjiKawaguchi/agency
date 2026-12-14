// The words of an open request with a page, loaded by the files that read them (see ../registry.ts).
import { pagePlaces } from '../en/pagePlaces'
import { pagePlaces as jaPagePlaces } from '../ja/pagePlaces'
import { registerWords } from '../registry'

registerWords('pagePlaces', { en: pagePlaces, ja: jaPagePlaces })
