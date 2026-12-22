package dinner;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Optional;

public class DinnerBook {
    private final Map<String, Dinner> dinners = new LinkedHashMap<>();

    public void add(Dinner dinner) {
        dinners.put(dinner.id(), dinner);
    }

    public Optional<Dinner> find(String id) {
        return Optional.ofNullable(dinners.get(id));
    }
}
