package gym;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.time.LocalDateTime;
import org.junit.jupiter.api.Test;

class FitnessClassTest {
    @Test
    void refusesABookingWhenFull() {
        var start = LocalDateTime.of(2027, 3, 1, 18, 0);
        var yoga = new FitnessClass(start, 1);
        yoga.book("m1", start.minusDays(1));
        assertEquals(BookingResult.FULL, yoga.book("m2", start.minusDays(1)));
    }
}
