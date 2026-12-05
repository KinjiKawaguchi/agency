// The words of a subscription's card, loaded by the files that read them (see ../registry.ts).
import { funding } from '../en/funding'
import { funding as jaFunding } from '../ja/funding'
import { registerWords } from '../registry'

registerWords('funding', { en: funding, ja: jaFunding })
