package library;

import java.math.BigDecimal;

/** The price is null for books the library did not buy. */
public record Book(String id, String title, boolean newRelease, BigDecimal price) {}
