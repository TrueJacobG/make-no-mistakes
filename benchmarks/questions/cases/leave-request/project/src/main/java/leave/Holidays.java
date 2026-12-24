package leave;

import java.time.LocalDate;
import java.util.Set;

/** Public holidays. */
public record Holidays(Set<LocalDate> days) {
    public boolean includes(LocalDate day) {
        return days.contains(day);
    }
}
