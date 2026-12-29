/** The page of the node's plugins. A plugin's name, what it reads and the names of its keys are the node's words. */
export const pluginsPage = {
  title: 'Plugins of this node',
  about:
    'While a plugin is on, a team can take the numbers it reads as targets. Turning it off keeps its teams and settings. A new plugin appears here once it is added to the configuration file of the machine that runs the node.',
  aboutOne: (plugin: string) => `About ${plugin}`,
  none: 'There are no plugins',
  key: { isSet: 'Set', notSet: 'Not set', howTo: (key: string) => `How to set ${key}`, steps: 'Put it into the environment of the node’s process, on the machine that runs the node, and restart the node. Its value is never shown here.' },
  broken: 'A rule is not kept',
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    pluginsPage: typeof pluginsPage
  }
}
