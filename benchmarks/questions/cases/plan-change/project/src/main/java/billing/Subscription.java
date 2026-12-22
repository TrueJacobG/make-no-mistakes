package billing;

import java.time.LocalDate;

/** trialEndsOn is null for customers who never had a trial. */
public record Subscription(String customerId, Plan plan, LocalDate periodStart, LocalDate renewsOn,
        LocalDate trialEndsOn, boolean paymentOverdue) {}
