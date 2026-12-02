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
    open: 'Open',
    more: 'More',
    send: 'Send',
    mic: 'Write by voice',
    [TALK_ICON]: 'Talk to',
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
    lock: 'Held',
    person: 'Person',
    agent: 'Agent',
    clock: 'Waiting',
    plug: 'Plugin',
  },
  states: { working: 'Working', idle: 'Idle', away: 'Not running' },
} as const
