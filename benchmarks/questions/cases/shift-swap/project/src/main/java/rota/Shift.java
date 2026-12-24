package rota;

import java.time.LocalDateTime;

public record Shift(String id, String job, LocalDateTime start, LocalDateTime end) {
    public Shift {
        if (!end.isAfter(start)) {
            throw new IllegalArgumentException("A shift ends after it starts");
        }
    }
}
