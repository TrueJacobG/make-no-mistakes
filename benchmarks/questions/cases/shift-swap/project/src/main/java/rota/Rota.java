package rota;

import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Who works which shift. */
public final class Rota {
    private final Map<String, Shift> shifts = new HashMap<>();
    private final Map<String, Employee> holders = new HashMap<>();

    public void schedule(Shift shift, Employee holder) {
        shifts.put(shift.id(), shift);
        holders.put(shift.id(), holder);
    }

    public Shift shift(String id) {
        Shift shift = shifts.get(id);
        if (shift == null) {
            throw new IllegalArgumentException("No such shift: " + id);
        }
        return shift;
    }

    public Employee holderOf(String id) {
        return holders.get(shift(id).id());
    }

    /** A person's shifts, earliest first. */
    public List<Shift> shiftsOf(Employee employee) {
        return shifts.values().stream()
                .filter(shift -> holders.get(shift.id()).equals(employee))
                .sorted(Comparator.comparing(Shift::start))
                .toList();
    }

    /** A manager gives a shift to someone else. */
    public void reassign(String id, Employee holder) {
        holders.put(shift(id).id(), holder);
    }
}
