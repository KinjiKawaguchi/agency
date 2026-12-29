// The words of the page of the recovery key, loaded by the files that read them (see ../registry.ts).
import { recoveryPage } from '../en/recoveryPage'
import { recoveryPage as jaRecoveryPage } from '../ja/recoveryPage'
import { registerWords } from '../registry'

registerWords('recoveryPage', { en: recoveryPage, ja: jaRecoveryPage })
