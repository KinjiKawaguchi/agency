// The words of the settings' page for what is still tried out, loaded by the files that read them (see ../registry.ts).
import { settingsDeveloper } from '../en/settingsDeveloper'
import { settingsDeveloper as jaSettingsDeveloper } from '../ja/settingsDeveloper'
import { registerWords } from '../registry'

registerWords('settingsDeveloper', { en: settingsDeveloper, ja: jaSettingsDeveloper })
