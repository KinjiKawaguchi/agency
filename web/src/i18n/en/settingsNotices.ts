// The page of the settings that says which browsers and apps are told what is new (`pages/settings/ui/notices`).
export const settingsNotices = {
  title: 'Notifications',
  receive: 'Get notifications in this browser',
  /** The name of the ⓘ at the end of a line that says what went wrong. */
  more: (what: string) => `${what} Details`,
  blocked: 'The browser blocks notifications.',
  allow: {
    safari: 'In Safari, open Settings, then Websites, then Notifications, and set this site to “Allow”.',
    other: 'Set the notifications of this site to “Allow” in the browser’s settings.',
    picture: 'Pressing the icon at the left of the address opens a small window, and in it “Notifications” is turned on.',
    press: 'Press the icon at the left of the address',
    turnOn: 'Turn on “Notifications”',
  },
  unsupported: 'This browser does not support notifications.',
  onlyOpen: 'They come only while Agency is open.',
  /** The switch that hangs from the one above. */
  whenClosed: 'Get them while Agency is closed too',
  stale: 'Notifications have stopped coming.',
  staleWhy: 'The home node’s key for sending notifications was changed, so it can no longer send to this browser. Resume them, and they come again.',
  resume: 'Resume notifications',
  late: 'The last notification did not arrive.',
  lateWhy: (when: string, company: string) => `The notification service run by ${company} did not accept the notification from ${when}. It is sent again by itself for a day. If this keeps happening, turn them off and on again.`,
  /** Stands for the company where the browser's push service is not a known one. */
  someCompany: 'the browser’s maker',
  notOn: 'Could not turn them on.',
  workerTimedOut: 'The browser didn’t finish setting up notifications in time.',
  stopWhenClosed: 'Stop notifications while Agency is closed',
  notCleared: 'Notifications while Agency is closed are off in this browser. The node could not remove its registration.',
  notOff: 'Could not turn them off.',
  notOffStill: 'They still come. Turn them off once more.',
  /** What the browser itself said when it refused, in its own words. */
  because: (reason: string) => `The browser said: ${reason}`,
  destinations: 'Devices that get notifications',
  thisBrowser: 'This browser',
  registered: (when: string) => `Registered ${when}`,
  stop: 'Stop notifications',
  stopFor: (label: string) => `Stop notifications to ${label}`,
  comesBack: 'They come again when Agency is opened there.',
  stopped: (label: string) => `${label} no longer gets notifications.`,
  stopFailed: 'Could not stop the notifications.',
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    settingsNotices: typeof settingsNotices
  }
}
