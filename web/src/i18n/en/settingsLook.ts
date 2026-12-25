// The page of the settings that says how the app looks and how words are put in (`pages/settings/ui/look`). What the other clients' settings say too is in `settingsScreen`.
export const settingsLook = {
  title: 'Display and input',
  display: 'Display',
  input: 'Input',
  inbox: 'Inbox',
  theme: 'Theme',
  themes: { auto: 'Match device', light: 'Light', dark: 'Dark' },
  /** The browser sends the speech away to turn it into text, which the owner agrees to once for a language. */
  consent: { title: 'Send your speech to the browser’s maker', about: 'It is used to turn it into text.' },
  confirm: {
    label: 'Confirm before sending',
    /** The name of the ⓘ beside it. */
    about: 'About the confirmation before sending',
    on: 'On',
    off: 'Off',
    /** What the picture shows, for who does not see it. */
    picture: 'When it is on, pressing Decide shows a confirmation, and you send from there. When it is off, pressing Decide signs and sends at once.',
    except: 'After you have read a changed explanation, it is asked even when this is off.',
    sent: 'Sent',
    request: 'Pick the colour of the new screen',
    /** The two options of the pictured request; the first is the one that is chosen. */
    sender: 'from bob',
    first: 'Blue',
    second: 'Green',
  },
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    settingsLook: typeof settingsLook
  }
}
