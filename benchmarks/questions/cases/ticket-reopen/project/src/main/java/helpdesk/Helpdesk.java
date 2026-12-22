package helpdesk;

import java.util.ArrayList;
import java.util.List;

public class Helpdesk {
    private final List<SupportTicket> tickets = new ArrayList<>();

    public SupportTicket open(String customerId, String subject, Priority priority) {
        var ticket = new SupportTicket("t" + (tickets.size() + 1), customerId, subject, priority);
        tickets.add(ticket);
        return ticket;
    }

    /** Handles a reply to an existing ticket and returns the ticket that holds it. */
    public SupportTicket receive(SupportTicket ticket, Message message) {
        ticket.add(message);
        return ticket;
    }

    public List<SupportTicket> tickets() {
        return List.copyOf(tickets);
    }
}
