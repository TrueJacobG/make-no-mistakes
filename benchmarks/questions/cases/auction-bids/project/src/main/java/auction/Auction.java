package auction;

import java.time.Instant;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Optional;

public final class Auction {
    private final String seller;
    private final long startingCents;
    private final long reserveCents;
    private final Instant endsAt;
    private final List<Bid> bids = new ArrayList<>();

    public Auction(String seller, long startingCents, long reserveCents, Instant endsAt) {
        this.seller = seller;
        this.startingCents = startingCents;
        this.reserveCents = reserveCents;
        this.endsAt = endsAt;
    }

    public String seller() {
        return seller;
    }

    public long startingCents() {
        return startingCents;
    }

    public long reserveCents() {
        return reserveCents;
    }

    public Instant endsAt() {
        return endsAt;
    }

    public void bid(String bidder, long cents, Instant at) {
        bids.add(new Bid(bidder, cents, at));
    }

    public List<Bid> bids() {
        return List.copyOf(bids);
    }

    public Optional<Bid> highest() {
        return bids.stream().max(Comparator.comparingLong(Bid::cents));
    }
}
