package leave;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.time.LocalDate;
import java.util.List;
import java.util.Set;
import org.junit.jupiter.api.Test;

class LeaveDeskTest {
    @Test
    void acceptedRequestIsBooked() {
        LeaveDesk desk = new LeaveDesk(new Holidays(Set.of()));
        Employee ana = new Employee("Ana", 20);
        Leave week = new Leave(LocalDate.of(2030, 6, 3), LocalDate.of(2030, 6, 7));

        assertTrue(desk.request(ana, week));
        assertEquals(List.of(week), ana.booked());
    }
}
