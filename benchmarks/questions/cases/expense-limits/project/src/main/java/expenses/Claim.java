package expenses;

import java.math.BigDecimal;
import java.time.LocalDate;

public record Claim(int id, String employeeId, Category category, BigDecimal amount, LocalDate spentOn,
        LocalDate filedOn, Status status) {
    public Claim withStatus(Status next) {
        return new Claim(id, employeeId, category, amount, spentOn, filedOn, next);
    }
}
