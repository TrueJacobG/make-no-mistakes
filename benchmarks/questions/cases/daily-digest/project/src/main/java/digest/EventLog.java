package digest;

import java.util.ArrayList;
import java.util.List;

public final class EventLog {
    private final List<Event> events = new ArrayList<>();

    public void add(Event event) {
        events.add(event);
    }

    /** All events, in the order they were added. */
    public List<Event> all() {
        return List.copyOf(events);
    }
}
