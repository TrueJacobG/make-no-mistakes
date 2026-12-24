package checkout;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

class CheckoutTest {
    @Test
    void chargesTheTotalToTheBankCard() {
        List<Long> charges = new ArrayList<>();
        Checkout checkout = new Checkout((customer, cents) -> charges.add(cents), new GiftCards());

        checkout.pay(new Order("c1", 4200));

        assertEquals(List.of(4200L), charges);
    }

    @Test
    void declinedOrderIsNotPaid() {
        Checkout checkout = new Checkout((customer, cents) -> false, new GiftCards());

        assertFalse(checkout.pay(new Order("c1", 4200)));
    }
}
