export const seatInvitation = {
  title: 'Invitation',
  how: 'Enter their email address to make an invitation link. Once they open it, you can approve them in Join approvals.',
  none: 'No invitation yet',
  waiting: 'Waiting for them to open the link',
  replace: 'A new invitation will end this link.',
  used: 'Link opened, awaiting approval',
  ended: 'Invitation ended',
  until: 'Deadline',
  unread: 'The invitation could not be read.',
  detailsUnread: 'The seat details could not be read.',
  asks: 'What to ask them about',
  undecided: 'Not decided yet',
  relays: 'Who answers for them',
  untilJoined: (seat: string) => `They answer until ${seat} joins.`,
  teamOwner: 'The team’s owner',
  unknown: 'Unknown member',
  approval: 'Changes need approval in the app.',
}

declare module '../words' {
  interface EnglishWords {
    seatInvitation: typeof seatInvitation
  }
}
