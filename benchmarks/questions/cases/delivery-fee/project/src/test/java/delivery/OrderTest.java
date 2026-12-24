package delivery;

import static org.junit.jupiter.api.Assertions.assertThrows;

import org.junit.jupiter.api.Test;

class OrderTest {
    @Test
    void parcelOverThirtyKilosIsRefused() {
        assertThrows(IllegalArgumentException.class, () -> new Order(1000, 30_001, Zone.LOCAL, false));
    }

    @Test
    void negativeGoodsAreRefused() {
        assertThrows(IllegalArgumentException.class, () -> new Order(-1, 1000, Zone.LOCAL, false));
    }
}
