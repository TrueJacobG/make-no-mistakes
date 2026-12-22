package shop;

public record Item(String sku, String name, long unitPriceCents, int quantity, boolean onSale) {}
