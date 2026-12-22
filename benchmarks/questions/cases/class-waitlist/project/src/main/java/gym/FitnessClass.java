package gym;

import java.time.LocalDateTime;
import java.util.ArrayList;
import java.util.List;

public class FitnessClass {
    private final LocalDateTime startsAt;
    private final int capacity;
    private final List<String> booked = new ArrayList<>();

    public FitnessClass(LocalDateTime startsAt, int capacity) {
        this.startsAt = startsAt;
        this.capacity = capacity;
    }

    public BookingResult book(String memberId, LocalDateTime now) {
        if (!now.isBefore(startsAt)) {
            return BookingResult.ALREADY_STARTED;
        }
        if (booked.contains(memberId)) {
            return BookingResult.ALREADY_BOOKED;
        }
        if (booked.size() >= capacity) {
            return BookingResult.FULL;
        }
        booked.add(memberId);
        return BookingResult.BOOKED;
    }

    /** Returns false when there was nothing to cancel or the class has started. */
    public boolean cancel(String memberId, LocalDateTime now) {
        return now.isBefore(startsAt) && booked.remove(memberId);
    }

    public List<String> booked() {
        return List.copyOf(booked);
    }
}
