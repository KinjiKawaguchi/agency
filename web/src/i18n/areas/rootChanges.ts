// The words of a change that waits for the root key's signature, loaded by the files that read them (see ../registry.ts).
import { rootChanges } from '../en/rootChanges'
import { rootChanges as jaRootChanges } from '../ja/rootChanges'
import { registerWords } from '../registry'

registerWords('rootChanges', { en: rootChanges, ja: jaRootChanges })
