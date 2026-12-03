// The units a duration is written in, loaded by the files that read them (see ../registry.ts).
import { durationUnits } from '../en/durationUnits'
import { durationUnits as jaDurationUnits } from '../ja/durationUnits'
import { registerWords } from '../registry'

registerWords('durationUnits', { en: durationUnits, ja: jaDurationUnits })
