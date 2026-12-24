package delivery;

import java.util.Objects;

/** An order ready to be priced. A parcel weighs from 1 g to 30 kg. */
public record Order(long goodsCents, int grams, Zone zone, boolean express) {
    public Order {
        Objects.requireNonNull(zone);
        if (goodsCents < 0) {
            throw new IllegalArgumentException("Goods cannot cost less than nothing");
        }
        if (grams < 1 || grams > 30_000) {
            throw new IllegalArgumentException("A parcel weighs from 1 g to 30 kg");
        }
    }
}
