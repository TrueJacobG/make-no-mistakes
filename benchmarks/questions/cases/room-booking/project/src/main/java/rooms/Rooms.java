package rooms;

import java.util.LinkedHashSet;
import java.util.Set;

public class Rooms {
    private final Set<String> roomIds = new LinkedHashSet<>();

    public void add(String roomId) {
        roomIds.add(roomId);
    }

    public boolean exists(String roomId) {
        return roomIds.contains(roomId);
    }
}
