export const nativeInbox = {
  confirm: {
    commentOnly: 'Only a comment is sent.',
    note: (text: string) => `Note: ${text}`,
    hint: 'It is signed in this browser, then sent to the team’s node. It cannot be taken back once signed. This is asked every time you decide, until you choose below not to be asked again.',
  },
  thread: {
    label: 'The explanation and the replies, newest first',
    writing: 'Writing a reply…',
    jumpToFirst: 'To the first explanation ↓',
  },
  box: {
    commentLabel: (from: string) => `Comment (optional). A question goes here too. Sent without a decision, it reaches ${from} and waits for a reply. Written with a decision, it is a note.`,
    needOption: 'To decide, choose an option.',
    overLimit: (most: string, over: string) => `A comment is at most ${most} characters. It is over by ${over}.`,
  },
  /** The setting that says whether a confirmation comes before deciding, as the Android app says it (`android/tools/settings-words.mjs`). The web's own words are in `settingsLook.confirm`. */
  settings: {
    title: 'Confirm before deciding',
    on: 'Ask',
    off: 'Do not ask',
    label: 'Ask for a confirmation before deciding',
    onNote: 'Pressing Decide shows a confirmation.',
    offNote: 'Pressing Decide signs and sends at once, except after you have read a changed explanation: then the confirmation is asked anyway.',
    hint: 'It cannot be taken back once signed. Choosing “Do not ask again (you can turn it back on in the settings)” in the confirmation turns this off.',
  },
}
