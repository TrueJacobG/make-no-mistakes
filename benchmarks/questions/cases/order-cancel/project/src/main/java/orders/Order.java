package orders;

import java.util.List;
import java.util.Optional;

public final class Order {
    private final String id;
    private final String customerId;
    private final List<Item> items;
    private final long paidCents;
    private final String voucher;
    private Status status = Status.PLACED;

    /** The voucher is a one-time discount code, or null. */
    public Order(String id, String customerId, List<Item> items, long paidCents, String voucher) {
        this.id = id;
        this.customerId = customerId;
        this.items = List.copyOf(items);
        this.paidCents = paidCents;
        this.voucher = voucher;
    }

    public String id() {
        return id;
    }

    public String customerId() {
        return customerId;
    }

    public List<Item> items() {
        return items;
    }

    public long paidCents() {
        return paidCents;
    }

    public Optional<String> voucher() {
        return Optional.ofNullable(voucher);
    }

    public Status status() {
        return status;
    }

    public void moveTo(Status next) {
        status = next;
    }
}
