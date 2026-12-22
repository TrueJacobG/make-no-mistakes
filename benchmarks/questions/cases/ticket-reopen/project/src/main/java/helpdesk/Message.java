package helpdesk;

import java.time.Instant;

/** automatic is true for messages that a mail system sent by itself. */
public record Message(String authorId, boolean fromCustomer, boolean automatic, String body, Instant sentAt) {}
