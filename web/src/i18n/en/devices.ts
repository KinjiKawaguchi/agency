// The devices words every page needs: the prompt to add this device, the name a new device gets, and the title of the home nodes.
export const devices = {
  promptNone: 'This device is not added yet. To decide or comment, it has to be added.',
  promptAdd: 'Add this device',
  promptPending: 'This device is waiting to be added. Open it to see the code to confirm.',
  promptSee: 'See the code',
  defaultLabel: 'Browser',
  homeNodeTitle: 'Home nodes',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    devices: typeof devices
  }
}
