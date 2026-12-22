package parking;

import java.time.LocalDateTime;

public record Stay(String plate, LocalDateTime enteredAt) {}
