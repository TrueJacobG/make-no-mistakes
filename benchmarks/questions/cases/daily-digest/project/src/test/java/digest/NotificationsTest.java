package digest;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.time.ZoneId;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import org.junit.jupiter.api.Test;

class NotificationsTest {
    @Test
    void mentionSendsOneMail() {
        List<String> recipients = new ArrayList<>();
        Notifications notifications = new Notifications((to, subject, body) -> recipients.add(to));

        notifications.mentioned(new Person("ana@example.com", ZoneId.of("Europe/Warsaw"), Set.of()), "T-1");

        assertEquals(List.of("ana@example.com"), recipients);
    }
}
