// What voice input is set to, and what this browser can do with it. Apart from the microphone's own code, so that the Settings screen loads none of it.
export { isOnDevice, problemOf, VOICE_LANGUAGES, wordsOf, type Recognition, type RecognitionClass, type RecognitionResultEvent, type VoiceLanguage, type VoiceProblem } from './recognizer'
export { mayListen, onVoiceSettings, useVoiceSettings, type VoiceChoices } from './settings'
