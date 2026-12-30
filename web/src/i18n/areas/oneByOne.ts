// The words of going through the requests one after another, loaded by the files that read them (see ../registry.ts).
import { oneByOne } from '../en/oneByOne'
import { oneByOne as jaOneByOne } from '../ja/oneByOne'
import { registerWords } from '../registry'

registerWords('oneByOne', { en: oneByOne, ja: jaOneByOne })
