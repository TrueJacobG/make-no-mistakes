package library;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.math.BigDecimal;
import java.time.LocalDate;
import org.junit.jupiter.api.Test;

class LoanDeskTest {
    @Test
    void aNewReleaseIsDueAfterAWeek() {
        var book = new Book("b1", "Dune", true, new BigDecimal("18.00"));
        var loan = new LoanDesk().lend(book, "m1", LocalDate.of(2027, 3, 1));
        assertEquals(LocalDate.of(2027, 3, 8), loan.dueOn());
    }
}
