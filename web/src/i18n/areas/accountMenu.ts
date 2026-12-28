// The words of the menu that opens from the person's own name, loaded by the files that read them (see ../registry.ts).
import { accountMenu } from '../en/accountMenu'
import { accountMenu as jaAccountMenu } from '../ja/accountMenu'
import { registerWords } from '../registry'

registerWords('accountMenu', { en: accountMenu, ja: jaAccountMenu })
