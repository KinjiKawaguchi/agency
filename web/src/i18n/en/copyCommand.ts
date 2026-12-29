/** A command to paste into a terminal, with the button that copies it. */
export const copyCommand = { copy: 'Copy the command', copied: 'Copied' } as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    copyCommand: typeof copyCommand
  }
}
