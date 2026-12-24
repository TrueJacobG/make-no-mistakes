package rota;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.time.LocalDateTime;
import java.util.List;
import org.junit.jupiter.api.Test;

class RotaTest {
    @Test
    void reassigningMovesTheShift() {
        Employee ana = new Employee("Ana", "barista", 40);
        Employee ben = new Employee("Ben", "barista", 40);
        Shift morning = new Shift("s1", "barista",
                LocalDateTime.of(2030, 4, 1, 6, 0), LocalDateTime.of(2030, 4, 1, 14, 0));
        Rota rota = new Rota();
        rota.schedule(morning, ana);

        rota.reassign("s1", ben);

        assertEquals(List.of(morning), rota.shiftsOf(ben));
        assertEquals(List.of(), rota.shiftsOf(ana));
    }
}
