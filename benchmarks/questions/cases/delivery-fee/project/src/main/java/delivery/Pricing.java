package delivery;

public final class Pricing {
    /** What the customer pays, in cents. */
    public long totalCents(Order order) {
        return order.goodsCents();
    }
}
