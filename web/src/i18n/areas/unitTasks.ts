// The words of the タスク tab of a unit's page, loaded by the files that read them (see ../registry.ts).
import { unitTasks } from '../en/unitTasks'
import { unitTasks as jaUnitTasks } from '../ja/unitTasks'
import { registerWords } from '../registry'

registerWords('unitTasks', { en: unitTasks, ja: jaUnitTasks })
