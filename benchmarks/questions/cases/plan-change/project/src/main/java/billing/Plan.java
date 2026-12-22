package billing;

public enum Plan {
    BASIC(1_000),
    PRO(2_500),
    TEAM(6_000);

    private final long monthlyCents;

    Plan(long monthlyCents) {
        this.monthlyCents = monthlyCents;
    }

    public long monthlyCents() {
        return monthlyCents;
    }
}
