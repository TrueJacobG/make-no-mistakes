package notes;

import java.time.Instant;

public record Comment(String id, String authorId, Instant postedAt, String text) {}
