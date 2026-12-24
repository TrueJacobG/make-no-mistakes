package digest;

import java.time.Instant;

public record Event(String itemId, String actorEmail, Kind kind, String detail, Instant at) {}
