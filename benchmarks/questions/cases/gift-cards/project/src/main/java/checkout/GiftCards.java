package checkout;

import java.util.HashMap;
import java.util.Map;
import java.util.Optional;

/** The gift cards we have sold. */
public final class GiftCards {
    private final Map<String, GiftCard> byCode = new HashMap<>();

    public void add(GiftCard card) {
        byCode.put(card.code(), card);
    }

    public Optional<GiftCard> find(String code) {
        return Optional.ofNullable(byCode.get(code));
    }
}
