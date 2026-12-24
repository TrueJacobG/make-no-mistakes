package checkout;

public final class Checkout {
    private final Bank bank;
    private final GiftCards giftCards;

    public Checkout(Bank bank, GiftCards giftCards) {
        this.bank = bank;
        this.giftCards = giftCards;
    }

    /** Returns whether the order is now paid. */
    public boolean pay(Order order) {
        return bank.charge(order.customerId(), order.totalCents());
    }
}
