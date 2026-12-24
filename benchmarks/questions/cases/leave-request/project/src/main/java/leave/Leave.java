package leave;

import java.time.LocalDate;

/** Vacation from one day to another, both included. */
public record Leave(LocalDate from, LocalDate to) {}
