package orders;

import java.util.HashMap;
import java.util.Map;

public final class Stock {
    private final Map<String, Integer> counts = new HashMap<>();

    public int count(String sku) {
        return counts.getOrDefault(sku, 0);
    }

    public void add(String sku, int quantity) {
        counts.merge(sku, quantity, Integer::sum);
    }

    public void take(String sku, int quantity) {
        if (quantity > count(sku)) {
            throw new IllegalStateException("Not enough in stock: " + sku);
        }
        counts.merge(sku, -quantity, Integer::sum);
    }
}
