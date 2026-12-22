package rooms;

import java.time.LocalDateTime;

public record Booking(String roomId, String personId, LocalDateTime from, LocalDateTime to) {}
