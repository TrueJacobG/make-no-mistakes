package library;

import java.time.LocalDate;

public record Receipt(String memberId, String title, LocalDate returnedOn) {}
