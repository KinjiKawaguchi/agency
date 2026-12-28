// The plugins of the node in the settings: the ones that are on, the ones that can be turned on, and where attaching happens. A plugin's name and what it
// reads are the node's words. Loaded with the pane that shows them, not with the settings.
export const settingsPlugins = {
  on: 'On',
  available: 'Can be turned on',
  noneOn: 'None.',
  attachedTo: 'Attached to: ',
  keys: 'Keys it uses: ',
  key: (name: string, isSet: boolean) => `${name} (${isSet ? 'set' : 'not set'})`,
  keysUnreadable: 'Its keys could not be read',
  /** Between two units, or two keys, of a list. */
  separator: ', ',
  turnOn: (name: string) => `Turn on ${name}`,
  turnOff: (name: string) => `Turn off ${name}`,
  turningOn: 'Turning on',
  turningOff: 'Turning off',
  switchFailed: {
    refused: 'Could not switch it. The node did not accept it.',
    unreachable: 'Could not switch it. The node cannot be reached.',
    couldNotAnswer: 'Could not switch it. The node could not answer just now.',
  },
  /** Read by the iPhone, Mac and Android apps, whose page of a unit has a state tab. */
  attachHint: 'To attach a plugin to a unit, open the unit’s State on the org screen.',
  /** The same on the web, where a unit has its plugins with its targets. */
  attachAtTargets: 'To attach a plugin to a unit, open the unit’s Targets on the org screen.',
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    settingsPlugins: typeof settingsPlugins
  }
}
