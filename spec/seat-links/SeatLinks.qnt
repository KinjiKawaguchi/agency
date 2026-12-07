// The claim links of the seats of one org (docs/protocol.md, "Claim links"): a link redeems the seat it was made for, so
// every version that is signed ends the links of the seats it changes (seat_links.rs). Safety only.
module SeatLinks {
  pure val SEATS = Set("s1", "s2")

  // The seats the definition has, the members hosted from a seat, and the claim of each seat: "none", "open" (a link
  // that was not redeemed), "redeemed" (a browser redeemed it), or "confirmed" (kept once its key is the member's).
  var seats: Set[str]
  var members: Set[str]
  var claim: str -> str
  // Ghost: the seats whose claim was redeemed at some time since the last version that changed the seat.
  var redeemed: Set[str]

  action init = all {
    seats' = SEATS,
    members' = Set(),
    claim' = SEATS.mapBy(_ => "none"),
    redeemed' = Set(),
  }

  // The owner makes a link for a seat; it replaces the claim there was.
  action makeLink(s) = all {
    seats.contains(s),
    claim.get(s) != "confirmed",
    claim' = claim.set(s, "open"),
    redeemed' = redeemed.exclude(Set(s)),
    seats' = seats,
    members' = members,
  }

  action redeem(s) = all {
    claim.get(s) == "open",
    claim' = claim.set(s, "redeemed"),
    redeemed' = redeemed.union(Set(s)),
    seats' = seats,
    members' = members,
  }

  // A version that takes the seat out (removed, merged, taken by a join, taken out by a unit key): its links end.
  action leave(s) = all {
    seats.contains(s),
    seats' = seats.exclude(Set(s)),
    claim' = claim.set(s, "none"),
    redeemed' = redeemed.exclude(Set(s)),
    members' = members,
  }

  // A version that hosts the seat: the claim a browser redeemed stays, as confirmed; every other link ends.
  action host(s) = all {
    seats.contains(s),
    seats' = seats.exclude(Set(s)),
    members' = members.union(Set(s)),
    claim' = claim.set(s, if (claim.get(s) == "redeemed") "confirmed" else "none"),
    redeemed' = redeemed,
  }

  // A version that adds a seat the definition does not have: it starts with no link.
  action add(s) = all {
    not(seats.contains(s)),
    not(members.contains(s)),
    seats' = seats.union(Set(s)),
    claim' = claim.set(s, "none"),
    redeemed' = redeemed.exclude(Set(s)),
    members' = members,
  }

  action step = any {
    nondet s = SEATS.oneOf()
    any { makeLink(s), redeem(s), leave(s), host(s), add(s) },
  }

  // A live link, open or redeemed, is of a seat the definition has.
  val NoLiveLinkWithoutSeat = SEATS.forall(s =>
    (claim.get(s) == "open" or claim.get(s) == "redeemed") implies seats.contains(s))
  // A claim that is confirmed is of a member hosted from the seat, and the seat is gone.
  val ConfirmedOnlyForMembers = SEATS.forall(s =>
    claim.get(s) == "confirmed" implies (members.contains(s) and not(seats.contains(s))))
  // A claim is confirmed only when a browser redeemed it.
  val ConfirmedWasRedeemed = SEATS.forall(s =>
    claim.get(s) == "confirmed" implies redeemed.contains(s))
  val SeatsAndMembersApart = seats.intersect(members) == Set()
}
