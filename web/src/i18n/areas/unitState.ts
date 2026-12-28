// The words of what happens in the teams of a unit, and of the org's progress, loaded by the files that read them (see ../registry.ts).
import { unitState } from '../en/unitState'
import { unitState as jaUnitState } from '../ja/unitState'
import { registerWords } from '../registry'

registerWords('unitState', { en: unitState, ja: jaUnitState })
