package digest;

public interface Mailer {
    /** Throws {@link IllegalStateException} when the message cannot be delivered. */
    void send(String to, String subject, String body);
}
