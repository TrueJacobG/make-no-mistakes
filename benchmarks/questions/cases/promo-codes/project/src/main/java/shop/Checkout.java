package shop;

public class Checkout {
    private static final long FREE_SHIPPING_FROM_CENTS = 5_000;
    private static final long SHIPPING_CENTS = 499;

    public OrderSummary summarize(Cart cart) {
        long subtotal = cart.subtotalCents();
        long shipping = subtotal >= FREE_SHIPPING_FROM_CENTS ? 0 : SHIPPING_CENTS;
        return new OrderSummary(subtotal, shipping, subtotal + shipping);
    }
}
