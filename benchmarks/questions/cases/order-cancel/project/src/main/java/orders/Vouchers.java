package orders;

import java.util.HashSet;
import java.util.Set;

/** One-time discount codes that have not been used. */
public final class Vouchers {
    private final Set<String> usable = new HashSet<>();

    public void add(String code) {
        usable.add(code);
    }

    public boolean isUsable(String code) {
        return usable.contains(code);
    }

    public void use(String code) {
        if (!usable.remove(code)) {
            throw new IllegalStateException("Voucher cannot be used: " + code);
        }
    }
}
