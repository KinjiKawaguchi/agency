// The names of the pages of the organization, loaded by the files that read them (see ../registry.ts).
import { orgPages } from '../en/orgPages'
import { orgPages as jaOrgPages } from '../ja/orgPages'
import { registerWords } from '../registry'

registerWords('orgPages', { en: orgPages, ja: jaOrgPages })
