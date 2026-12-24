package auction;

import java.time.Instant;

public record Bid(String bidder, long cents, Instant at) {}
