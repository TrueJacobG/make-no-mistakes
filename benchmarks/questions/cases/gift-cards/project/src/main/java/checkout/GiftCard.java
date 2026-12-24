package checkout;

import java.time.LocalDate;

public final class GiftCard {
    private final String code;
    private final LocalDate expiresOn;
    private long balanceCents;

    public GiftCard(String code, long balanceCents, LocalDate expiresOn) {
        this.code = code;
        this.balanceCents = balanceCents;
        this.expiresOn = expiresOn;
    }

    public String code() {
        return code;
    }

    public LocalDate expiresOn() {
        return expiresOn;
    }

    public long balanceCents() {
        return balanceCents;
    }

    public void take(long cents) {
        if (cents < 0 || cents > balanceCents) {
            throw new IllegalArgumentException("Not on the card: " + cents);
        }
        balanceCents -= cents;
    }
}
