package auction;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.time.Instant;
import org.junit.jupiter.api.Test;

class AuctionTest {
    @Test
    void highestBidIsTheLargest() {
        Auction auction = new Auction("sam", 1000, 2000, Instant.parse("2030-05-01T12:00:00Z"));

        auction.bid("ana", 1000, Instant.parse("2030-04-30T09:00:00Z"));
        auction.bid("ben", 1200, Instant.parse("2030-04-30T10:00:00Z"));

        assertEquals("ben", auction.highest().orElseThrow().bidder());
    }
}
