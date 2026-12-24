package digest;

public final class Notifications {
    private final Mailer mailer;

    public Notifications(Mailer mailer) {
        this.mailer = mailer;
    }

    public void mentioned(Person person, String itemId) {
        mailer.send(person.email(), "You were mentioned", "You were mentioned on " + itemId + ".");
    }
}
