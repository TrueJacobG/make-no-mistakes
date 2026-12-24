package checkout;

public interface Bank {
    /** Charges the customer's bank card. Returns false when the bank declines. */
    boolean charge(String customerId, long cents);
}
