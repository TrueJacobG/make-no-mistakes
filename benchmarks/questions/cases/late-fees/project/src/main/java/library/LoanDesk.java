package library;

import java.time.LocalDate;

public class LoanDesk {
    private static final int REGULAR_DAYS = 21;
    private static final int NEW_RELEASE_DAYS = 7;

    public Loan lend(Book book, String memberId, LocalDate today) {
        int days = book.newRelease() ? NEW_RELEASE_DAYS : REGULAR_DAYS;
        return new Loan(book, memberId, today, today.plusDays(days));
    }

    public Receipt giveBack(Loan loan, LocalDate today) {
        return new Receipt(loan.memberId(), loan.book().title(), today);
    }
}
