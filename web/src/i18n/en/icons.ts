import { TALK_ICON } from '../../icons/names'

// The words of the icons (design/icons): what an icon-only button is called, as its title and its name for a screen reader, one word for one meaning; and what a state mark says.
export const icons = {
  words: {
    search: 'Search',
    filter: 'Filter',
    sort: 'Sort',
    add: 'Add',
    close: 'Close',
    back: 'Back',
    open: 'Expand',
    more: 'More',
    send: 'Send',
    mic: 'Voice input',
    [TALK_ICON]: 'Talk',
    inbox: 'Inbox',
    org: 'Organization',
    settings: 'Settings',
    edit: 'Edit',
    remove: 'Remove',
    refresh: 'Read again',
    copy: 'Copy',
    link: 'Open elsewhere',
    bell: 'Notifications',
    check: 'Done',
    lock: 'Held reply',
    person: 'Person',
    agent: 'Agent',
    clock: 'Waiting',
    plug: 'Plugin',
    key: 'Agent key',
    'key-revoked': 'Agent key (revoked)',
    dock: 'Dock to the side',
    float: 'Float',
    minimize: 'Minimize',
    up: 'Up',
    display: 'Display',
    devices: 'Browsers and apps',
    home: 'Home node',
    people: 'Members',
    history: 'Change history',
    shield: 'Recovery key',
    info: 'About this',
    leave: 'Sign out',
    code: 'Developer',
    latency: 'Latency',
    'person-add': 'Invite',
    'person-check': 'Join approvals',
    joined: 'Joined',
    mail: 'Email not set',
    'not-joined': 'Not joined',
    outside: 'Outside',
    reply: 'Needs a reply',
    sign: 'Needs a signature',
    'stand-in': 'Answer for another',
    handled: 'Handled',
    newest: 'Newest first',
  },
  states: { working: 'Working', idle: 'Idle', away: 'Not running' },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    icons: typeof icons
  }
}
