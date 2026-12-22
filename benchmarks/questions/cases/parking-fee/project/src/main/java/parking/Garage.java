package parking;

import java.time.LocalDateTime;
import java.util.HashMap;
import java.util.Map;

public class Garage {
    private final Map<String, Stay> parked = new HashMap<>();

    public void enter(String plate, LocalDateTime now) {
        parked.put(plate, new Stay(plate, now));
    }

    public void leave(String plate, LocalDateTime now) {
        parked.remove(plate);
    }

    public boolean isParked(String plate) {
        return parked.containsKey(plate);
    }
}
