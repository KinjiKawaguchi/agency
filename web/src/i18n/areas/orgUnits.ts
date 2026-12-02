// The words of the org screen's unit tree, loaded by the files that read them (see ../registry.ts).
import { orgUnits } from '../en/orgUnits'
import { orgUnits as jaOrgUnits } from '../ja/orgUnits'
import { registerWords } from '../registry'

registerWords('orgUnits', { en: orgUnits, ja: jaOrgUnits })
