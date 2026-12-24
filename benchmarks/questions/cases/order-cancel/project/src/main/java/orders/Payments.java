package orders;

public interface Payments {
    /** Sends money back. Returns false when the payment provider refuses. */
    boolean refund(String customerId, long cents);
}
