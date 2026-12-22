package notes;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.time.Instant;
import org.junit.jupiter.api.Test;

class CommentThreadTest {
    @Test
    void keepsCommentsInOrder() {
        var thread = new CommentThread();
        var ada = new User("u1", Role.MEMBER, false);
        thread.post(ada, "first", Instant.EPOCH);
        thread.post(ada, "second", Instant.EPOCH);
        assertEquals("second", thread.comments().get(1).text());
    }
}
