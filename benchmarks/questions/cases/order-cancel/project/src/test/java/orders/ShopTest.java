package orders;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import java.util.List;
import org.junit.jupiter.api.Test;

class ShopTest {
    @Test
    void placingAnOrderTakesStockAndUsesTheVoucher() {
        Stock stock = new Stock();
        stock.add("mug", 5);
        Vouchers vouchers = new Vouchers();
        vouchers.add("WELCOME");
        Shop shop = new Shop(stock, vouchers, (customer, cents) -> true);

        shop.place(new Order("o1", "c1", List.of(new Item("mug", 2)), 1600, "WELCOME"));

        assertEquals(3, stock.count("mug"));
        assertFalse(vouchers.isUsable("WELCOME"));
    }
}
