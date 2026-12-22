package billing;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.time.LocalDate;
import org.junit.jupiter.api.Test;

class BillingTest {
    @Test
    void renewsForAnotherMonth() {
        var current = new Subscription("c1", Plan.PRO, LocalDate.of(2027, 3, 1), LocalDate.of(2027, 4, 1),
                null, false);
        assertEquals(LocalDate.of(2027, 5, 1), new Billing().renew(current).renewsOn());
    }
}
