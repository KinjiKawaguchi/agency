// The words of the card on the name of an agent or a person, loaded by the files that read them (see ../registry.ts).
import { whoCard } from '../en/whoCard'
import { whoCard as jaWhoCard } from '../ja/whoCard'
import { registerWords } from '../registry'

registerWords('whoCard', { en: whoCard, ja: jaWhoCard })
