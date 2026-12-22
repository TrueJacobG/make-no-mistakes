package rooms;

import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class RoomsTest {
    @Test
    void knowsAnAddedRoom() {
        var rooms = new Rooms();
        rooms.add("blue");
        assertTrue(rooms.exists("blue"));
    }
}
