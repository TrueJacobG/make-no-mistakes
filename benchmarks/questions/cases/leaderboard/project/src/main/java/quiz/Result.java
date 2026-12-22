package quiz;

import java.time.Instant;

public record Result(String playerId, int points, Instant finishedAt) {}
