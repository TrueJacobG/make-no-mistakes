package expenses;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.math.BigDecimal;
import java.time.LocalDate;
import org.junit.jupiter.api.Test;

class ClaimBookTest {
    @Test
    void listsTheClaimsOfOneEmployee() {
        var book = new ClaimBook();
        var day = LocalDate.of(2027, 3, 1);
        book.file("e1", Category.MEALS, new BigDecimal("20.00"), day, day);
        book.file("e2", Category.TRAVEL, new BigDecimal("90.00"), day, day);
        assertEquals(1, book.claimsOf("e1").size());
    }
}
