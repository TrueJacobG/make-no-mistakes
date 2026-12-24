package orders;

import java.util.HashMap;
import java.util.Map;
import java.util.Optional;

public final class Shop {
    private final Stock stock;
    private final Vouchers vouchers;
    private final Payments payments;
    private final Map<String, Order> orders = new HashMap<>();

    public Shop(Stock stock, Vouchers vouchers, Payments payments) {
        this.stock = stock;
        this.vouchers = vouchers;
        this.payments = payments;
    }

    public void place(Order order) {
        order.items().forEach(item -> stock.take(item.sku(), item.quantity()));
        order.voucher().ifPresent(vouchers::use);
        orders.put(order.id(), order);
    }

    public Optional<Order> find(String id) {
        return Optional.ofNullable(orders.get(id));
    }
}
