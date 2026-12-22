package quiz;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.time.Instant;
import org.junit.jupiter.api.Test;

class ScoreboardTest {
    @Test
    void addsUpPoints() {
        var board = new Scoreboard();
        board.add(new Player("p1", "Ada", false));
        board.record(new Result("p1", 7, Instant.EPOCH));
        board.record(new Result("p1", 5, Instant.EPOCH));
        assertEquals(12, board.pointsOf("p1"));
    }
}
