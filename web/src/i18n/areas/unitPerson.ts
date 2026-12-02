// The words of the page of a person or an agent, loaded by the files that read them (see ../registry.ts).
import { unitPerson } from '../en/unitPerson'
import { unitPerson as jaUnitPerson } from '../ja/unitPerson'
import { registerWords } from '../registry'

registerWords('unitPerson', { en: unitPerson, ja: jaUnitPerson })
