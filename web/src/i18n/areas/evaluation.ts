// The words of the evaluation area, loaded by the files that read them (see ../registry.ts).
import { evaluation } from '../en/evaluation'
import { evaluation as jaEvaluation } from '../ja/evaluation'
import { registerWords } from '../registry'

registerWords('evaluation', { en: evaluation, ja: jaEvaluation })
