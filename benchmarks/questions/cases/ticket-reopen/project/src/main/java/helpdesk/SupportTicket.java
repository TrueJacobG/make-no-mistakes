package helpdesk;

import java.time.Instant;
import java.util.ArrayList;
import java.util.List;

public class SupportTicket {
    private final String id;
    private final String customerId;
    private final String subject;
    private final Priority priority;
    private final List<Message> messages = new ArrayList<>();
    private Status status = Status.OPEN;
    private Agent assignee;
    private Instant resolvedAt;

    public SupportTicket(String id, String customerId, String subject, Priority priority) {
        this.id = id;
        this.customerId = customerId;
        this.subject = subject;
        this.priority = priority;
    }

    public void assign(Agent agent) {
        assignee = agent;
    }

    public void resolve(Instant now) {
        status = Status.RESOLVED;
        resolvedAt = now;
    }

    public void close() {
        status = Status.CLOSED;
    }

    public void add(Message message) {
        messages.add(message);
    }

    public String id() {
        return id;
    }

    public String customerId() {
        return customerId;
    }

    public String subject() {
        return subject;
    }

    public Priority priority() {
        return priority;
    }

    public Status status() {
        return status;
    }

    public Agent assignee() {
        return assignee;
    }

    public Instant resolvedAt() {
        return resolvedAt;
    }

    public List<Message> messages() {
        return List.copyOf(messages);
    }
}
