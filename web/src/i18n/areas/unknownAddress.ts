// The words of an address that no page answers, loaded by the file that reads them (see ../registry.ts).
import { unknownAddress } from '../en/unknownAddress'
import { unknownAddress as jaUnknownAddress } from '../ja/unknownAddress'
import { registerWords } from '../registry'

registerWords('unknownAddress', { en: unknownAddress, ja: jaUnknownAddress })
