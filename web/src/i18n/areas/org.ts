// The words of the org area, loaded by the files that read them (see ../registry.ts).
import { org } from '../en/org'
import { org as jaOrg } from '../ja/org'
import { registerWords } from '../registry'

registerWords('org', { en: org, ja: jaOrg })
