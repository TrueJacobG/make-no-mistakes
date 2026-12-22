package helpdesk;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.time.Instant;
import org.junit.jupiter.api.Test;

class HelpdeskTest {
    @Test
    void keepsAReplyOnItsTicket() {
        var helpdesk = new Helpdesk();
        var ticket = helpdesk.open("c1", "Printer", Priority.NORMAL);
        helpdesk.receive(ticket, new Message("c1", true, false, "Still broken", Instant.EPOCH));
        assertEquals(1, ticket.messages().size());
    }
}
