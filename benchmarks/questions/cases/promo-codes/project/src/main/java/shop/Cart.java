package shop;

import java.util.List;

public record Cart(List<Item> items) {
    public long subtotalCents() {
        return items.stream().mapToLong(item -> item.unitPriceCents() * item.quantity()).sum();
    }
}
