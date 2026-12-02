// The words of the 状態 tab of a unit's page, loaded by the files that read them (see ../registry.ts).
import { unitState } from '../en/unitState'
import { unitState as jaUnitState } from '../ja/unitState'
import { registerWords } from '../registry'

registerWords('unitState', { en: unitState, ja: jaUnitState })
