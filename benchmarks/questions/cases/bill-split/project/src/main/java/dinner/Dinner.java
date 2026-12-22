package dinner;

import java.util.List;

public record Dinner(String id, String place, List<String> attendeeIds, long totalCents) {}
