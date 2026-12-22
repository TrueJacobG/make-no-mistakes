package parking;

import static org.junit.jupiter.api.Assertions.assertFalse;

import java.time.LocalDateTime;
import org.junit.jupiter.api.Test;

class GarageTest {
    @Test
    void forgetsACarThatLeft() {
        var garage = new Garage();
        var now = LocalDateTime.of(2027, 3, 1, 9, 0);
        garage.enter("KR1", now);
        garage.leave("KR1", now.plusHours(1));
        assertFalse(garage.isParked("KR1"));
    }
}
