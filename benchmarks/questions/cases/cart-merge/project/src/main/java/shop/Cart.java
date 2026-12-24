package shop;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

public final class Cart {
    public static final int MAX_PER_PRODUCT = 10;

    private final Catalog catalog;
    private final Map<String, Integer> quantities = new LinkedHashMap<>();

    public Cart(Catalog catalog) {
        this.catalog = catalog;
    }

    public void add(String sku, int quantity) {
        Product product = catalog.find(sku)
                .orElseThrow(() -> new IllegalArgumentException("No such product: " + sku));
        if (product.discontinued()) {
            throw new IllegalArgumentException("No longer sold: " + sku);
        }
        if (quantity < 1 || quantity > MAX_PER_PRODUCT - quantities.getOrDefault(sku, 0)) {
            throw new IllegalArgumentException("Between 1 and " + MAX_PER_PRODUCT + " per product");
        }
        quantities.merge(sku, quantity, Integer::sum);
    }

    public void remove(String sku) {
        quantities.remove(sku);
    }

    public void clear() {
        quantities.clear();
    }

    public List<CartLine> lines() {
        return quantities.entrySet().stream()
                .map(entry -> new CartLine(entry.getKey(), entry.getValue()))
                .toList();
    }
}
