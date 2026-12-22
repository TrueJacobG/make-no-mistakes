package expenses;

import java.math.BigDecimal;
import java.time.LocalDate;
import java.util.ArrayList;
import java.util.List;

public class ClaimBook {
    private final List<Claim> claims = new ArrayList<>();

    public Claim file(String employeeId, Category category, BigDecimal amount, LocalDate spentOn, LocalDate today) {
        var claim = new Claim(claims.size(), employeeId, category, amount, spentOn, today, Status.APPROVED);
        claims.add(claim);
        return claim;
    }

    /** A manager decides about a claim that is waiting. */
    public Claim decide(int id, boolean approved) {
        var claim = claims.get(id);
        if (claim.status() != Status.PENDING) {
            throw new IllegalStateException("Claim " + id + " is not waiting");
        }
        var decided = claim.withStatus(approved ? Status.APPROVED : Status.REJECTED);
        claims.set(id, decided);
        return decided;
    }

    public List<Claim> claimsOf(String employeeId) {
        return claims.stream().filter(claim -> claim.employeeId().equals(employeeId)).toList();
    }
}
