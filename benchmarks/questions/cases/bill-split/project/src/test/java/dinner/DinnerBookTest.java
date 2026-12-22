package dinner;

import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.junit.jupiter.api.Test;

class DinnerBookTest {
    @Test
    void findsAnAddedDinner() {
        var book = new DinnerBook();
        book.add(new Dinner("d1", "Luigi's", List.of("ada", "bob"), 4_200));
        assertTrue(book.find("d1").isPresent());
    }
}
