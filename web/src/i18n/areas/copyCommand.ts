// The words of a command to copy, loaded by the files that read them (see ../registry.ts).
import { copyCommand } from '../en/copyCommand'
import { copyCommand as jaCopyCommand } from '../ja/copyCommand'
import { registerWords } from '../registry'

registerWords('copyCommand', { en: copyCommand, ja: jaCopyCommand })
