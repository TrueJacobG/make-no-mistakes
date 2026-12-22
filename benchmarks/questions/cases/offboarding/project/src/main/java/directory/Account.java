package directory;

/** managerId is null for people who report to nobody. */
public record Account(String id, String managerId, Role role, boolean active) {}
