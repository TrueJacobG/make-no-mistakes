package digest;

import java.time.ZoneId;
import java.util.Set;

public record Person(String email, ZoneId zone, Set<String> follows) {}
