/** The question that comes before the first speech leaves the browser. */
export const voiceConsent = {
  title: (company: string) => `Send your speech to ${company}?`,
  about: (browser: string, company: string) => `${browser}’s speech recognition is used. What you say goes to ${company}, and comes into the field as text.`,
  cancel: 'Cancel',
  agree: 'Agree and turn on',
  /** The browser, as a sentence starts with it, and the company it sends the speech to. A browser that does not say its name is not guessed at. */
  who: {
    chrome: { browser: 'Chrome', company: 'Google' },
    edge: { browser: 'Edge', company: 'Microsoft' },
    safari: { browser: 'Safari', company: 'Apple' },
    other: { browser: 'The browser', company: 'the browser’s maker' },
  },
  /** What the picture shows, for who does not see it. */
  picture: (company: string) => `What you say goes to ${company}, and comes back into the field as text.`,
  said: 'Meet at ten',
  here: 'This browser',
  speech: 'Speech',
  text: 'Text',
  /** One letter, for the text that comes back. */
  letter: 'A',
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    voiceConsent: typeof voiceConsent
  }
}
