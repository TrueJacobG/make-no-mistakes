package workshop;

import java.time.LocalDate;
import java.util.Objects;

public record Job(int number, LocalDate droppedOff, LocalDate promised, boolean express, Status status) {
    public Job {
        Objects.requireNonNull(droppedOff);
        Objects.requireNonNull(promised);
        Objects.requireNonNull(status);
        if (promised.isBefore(droppedOff)) {
            throw new IllegalArgumentException("A bike cannot be promised before it arrives");
        }
    }
}
