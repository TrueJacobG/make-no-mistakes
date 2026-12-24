package shop;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.util.List;
import org.junit.jupiter.api.Test;

class VisitTest {
    private final Catalog catalog = new Catalog();

    @Test
    void signedInVisitorSeesTheAccountCart() {
        catalog.put(new Product("mug", "Mug", 900, false));
        Cart saved = new Cart(catalog);
        saved.add("mug", 2);
        Visit visit = new Visit(new Cart(catalog));

        visit.signIn(new Account("ana@example.com", saved));

        assertEquals(List.of(new CartLine("mug", 2)), visit.cart().lines());
    }

    @Test
    void cartTakesAtMostTenOfAProduct() {
        catalog.put(new Product("mug", "Mug", 900, false));
        Cart cart = new Cart(catalog);
        cart.add("mug", 10);

        assertThrows(IllegalArgumentException.class, () -> cart.add("mug", 1));
    }
}
