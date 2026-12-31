// The words of the question whether speech may be sent away, loaded by the files that read them (see ../registry.ts).
import { voiceConsent } from '../en/voiceConsent'
import { voiceConsent as jaVoiceConsent } from '../ja/voiceConsent'
import { registerWords } from '../registry'

registerWords('voiceConsent', { en: voiceConsent, ja: jaVoiceConsent })
