/** Names in a sentence as English reads them: "App", "App and Web", "App, Web and Lab". */
export const namesOf = (names: readonly string[]): string => new Intl.ListFormat('en-GB').format(names)
