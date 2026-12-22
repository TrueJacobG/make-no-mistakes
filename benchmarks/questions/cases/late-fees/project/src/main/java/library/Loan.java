package library;

import java.time.LocalDate;

public record Loan(Book book, String memberId, LocalDate borrowedOn, LocalDate dueOn) {}
