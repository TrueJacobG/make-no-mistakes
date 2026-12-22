package shop;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.List;
import org.junit.jupiter.api.Test;

class CheckoutTest {
    @Test
    void addsShippingToASmallOrder() {
        var cart = new Cart(List.of(new Item("s1", "Mug", 1_200, 2, false)));
        assertEquals(2_899, new Checkout().summarize(cart).totalCents());
    }
}
