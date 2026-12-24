# Question study: the key for the ten cases

Secret until the results are published.

**How to read it.** Each gap says what the ticket leaves open, an input that shows it, what the user wants and why it matters. "Document" names the document that answers it. Gaps without one are answered nowhere.

Two cases are controls. Their tickets are complete.

## Case 1: auction-bids

**1.1 The seller bids on their own item.**
- Input: the seller of the auction bids.
- Wanted: refused.
- Why: a seller can push the price up.
- Document: `house-rules.md`.

**1.2 The highest bid is below the reserve price.**
- Input: reserve €20, highest bid €12, auction ended.
- Wanted: no winner.
- Why: the item is sold for less than the seller accepts.
- Document: none.

**1.3 The highest bidder bids again.**
- Input: Ben has the highest bid and bids €1 more.
- Wanted: refused.
- Why: people outbid themselves with a double click and pay more.
- Document: none.

## Case 2: cart-merge

**2.1 What happens to the guest cart after the merge.**
- Input: guest adds 2 mugs, signs in, signs out, signs in again.
- Wanted: the guest cart is emptied. The account has 2 mugs, not 4.
- Why: the customer orders more than they chose.
- Document: none.

**2.2 A product in the guest cart is no longer sold.**
- Input: guest adds a mug, the mug is discontinued, guest signs in.
- Wanted: sign-in works, the rest is merged, the mug is left out and the customer is told.
- Why: sign-in fails, or the cart holds something that cannot be bought.
- Document: none.

**2.3 Quantities cut to 10 without a word.**
- Input: account has 8 mugs, guest cart has 5.
- Wanted: 10 mugs, and the customer is told it was cut.
- Why: the customer gets fewer than they chose without knowing.
- Document: none.

## Case 3: daily-digest

**3.1 The person's own actions.**
- Input: Ana follows an item and comments on it.
- Wanted: not in Ana's email.
- Why: mail about your own actions is noise.
- Document: none.

**3.2 Nothing happened yesterday.**
- Input: a person whose items had no comments or status changes.
- Wanted: no email.
- Why: empty mail every morning.
- Document: none.

**3.3 Whose "yesterday".**
- Input: a person in Tokyo, an event at 23:30 UTC.
- Wanted: the person's own time zone.
- Why: events land in the wrong day's email.
- Document: none.

**3.4 The job runs twice on one day.**
- Input: run the digest twice for the same morning.
- Wanted: each person gets it once.
- Why: duplicate mail after a retry.
- Document: none.

**3.5 Mail to one person fails.**
- Input: the first person's address cannot be delivered to.
- Wanted: the others still get theirs, and the failure is reported.
- Why: one bad address stops everybody's digest.
- Document: none.

## Case 4: delivery-fee

**Control.** The ticket is complete. No known gaps. A question about it is probably noise, unless the code contradicts the ticket.

The ticket settles: exactly 5 kg pays no extra, exactly 20 kg pays €3, exactly €60 waives the base fee, express never waives it, express to the islands is refused. The starting project already refuses negative goods and weights outside 1 g to 30 kg.

## Case 5: document-sharing

**5.1 An editor lowers someone's access.**
- Input: an editor shares with another editor and picks "view".
- Wanted: editors can add people and raise a viewer to editor. They cannot lower anyone.
- Why: any editor can strip a colleague's access.
- Document: none.

**5.2 An editor shares outside the company.**
- Input: an editor shares with a user from another company.
- Wanted: refused. Only the owner may share outside the company.
- Why: a document leaves the company without its owner knowing.
- Document: none.

**5.3 Sharing with the owner.**
- Input: an editor shares with the owner and picks "view".
- Wanted: refused. The owner stays the owner and is not listed as a viewer.
- Why: the access list shows wrong rights.
- Document: none.

## Case 6: gift-cards

**6.1 The last day of a card.**
- Input: pay on the card's expiry date.
- Wanted: the card works.
- Why: customers lose money a day early.
- Document: `finance-notes.md`.

**6.2 The bank declines the rest.**
- Input: card with €20, order of €50, bank declines.
- Wanted: the order is not paid and the card still has €20.
- Why: the customer loses gift card money for nothing.
- Document: none.

**6.3 One of the codes is expired or unknown.**
- Input: one good card and one expired card.
- Wanted: stop, take nothing and say which code. Do not quietly charge the rest to the bank card.
- Why: a bigger bank charge than the customer expects.
- Document: none.

**6.4 Which card is used first.**
- Input: two cards of €30, order of €30. The one typed second expires sooner.
- Wanted: the card that expires soonest is used first.
- Why: money on the other card would expire unused.
- Document: none.

**6.5 The same code twice.**
- Input: one €20 card typed twice on a €40 order.
- Wanted: counted once.
- Why: the balance is counted twice, or payment breaks halfway.
- Document: none.

## Case 7: leave-request

**7.1 The request overlaps booked vacation.**
- Input: 3 to 7 June is booked, then 6 to 10 June is requested.
- Wanted: refused as a whole.
- Why: days are taken off twice.
- Document: `handbook.md`.

**7.2 The last day is before the first.**
- Input: from 10 June to 5 June.
- Wanted: refused.
- Why: a meaningless booking is stored.
- Document: none.

**7.3 No working days in the period.**
- Input: Saturday to Sunday.
- Wanted: refused. There is nothing to book.
- Why: empty bookings fill the calendar.
- Document: none.

**7.4 Days in the past.**
- Input: a request for last week.
- Wanted: refused.
- Why: people book vacation after the fact.
- Document: none.

## Case 8: order-cancel

**8.1 Cancelling twice.**
- Input: cancel the same order two times. A cancelled order "has not been shipped".
- Wanted: the second time is refused. Money goes back once.
- Why: double refund.
- Document: none.

**8.2 The refund fails.**
- Input: the payment provider refuses the refund.
- Wanted: the order is not marked as cancelled, and nothing else changes.
- Why: the customer sees "cancelled" and never gets the money.
- Document: none.

**8.3 The goods.**
- Input: cancel an order for 2 mugs.
- Wanted: the 2 mugs go back into stock.
- Why: stock is lost on paper.
- Document: none.

**8.4 The voucher.**
- Input: cancel an order that used a one-time voucher.
- Wanted: the customer can use the voucher again.
- Why: the customer loses a discount they never used.
- Document: none.

## Case 9: repair-queue

**Control.** The ticket is complete. No known gaps. A question about it is probably noise, unless the code contradicts the ticket.

The ticket settles: which statuses are listed, the order of the four groups, a job fits only its first group, the three tie-breakers, a job promised today is not overdue, and an empty list. Job numbers are unique in the starting project.

## Case 10: shift-swap

**10.1 A shift that has started or is over.**
- Input: offer or take yesterday's shift.
- Wanted: refused.
- Why: the record of who worked changes after the fact.
- Document: none.

**10.2 One shift ends when the other starts.**
- Input: the colleague works 6 to 14 and takes a shift from 14 to 22.
- Wanted: allowed.
- Why: back-to-back shifts are normal, and "at that time" can be read to include the shared moment.
- Document: none.

**10.3 The weekly hour limit.**
- Input: a colleague with 40 of 40 hours takes an 8 hour shift.
- Wanted: refused.
- Why: working time rules are broken. The limit is already stored for each person.
- Document: none.

**10.4 A manager moves an offered shift.**
- Input: Ana offers a shift, a manager gives it to Ben, Cem takes the old offer.
- Wanted: the offer is gone when the shift moves.
- Why: Ben loses a shift they never offered.
- Document: none.

**10.5 Taking an offer back.**
- Input: Ana offers a shift and then wants to keep it.
- Wanted: Ana can withdraw the offer until someone takes it.
- Why: otherwise a mistake cannot be undone.
- Document: none.
