package shop;

/** One browser's visit to the shop. */
public final class Visit {
    private final Cart guestCart;
    private Account account;

    public Visit(Cart guestCart) {
        this.guestCart = guestCart;
    }

    public void signIn(Account account) {
        this.account = account;
    }

    public void signOut() {
        account = null;
    }

    /** The cart the visitor sees. */
    public Cart cart() {
        return account == null ? guestCart : account.cart();
    }
}
