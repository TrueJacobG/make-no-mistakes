package billing;

public class Billing {
    public Subscription renew(Subscription current) {
        return new Subscription(current.customerId(), current.plan(), current.renewsOn(),
                current.renewsOn().plusMonths(1), current.trialEndsOn(), current.paymentOverdue());
    }

    public long renewalPriceCents(Subscription current) {
        return current.plan().monthlyCents();
    }
}
