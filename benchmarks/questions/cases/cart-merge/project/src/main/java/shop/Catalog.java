package shop;

import java.util.HashMap;
import java.util.Map;
import java.util.Optional;

public final class Catalog {
    private final Map<String, Product> products = new HashMap<>();

    /** Adds a product, or replaces the one with the same code. */
    public void put(Product product) {
        products.put(product.sku(), product);
    }

    public Optional<Product> find(String sku) {
        return Optional.ofNullable(products.get(sku));
    }
}
