package workshop;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.time.LocalDate;
import java.util.List;
import org.junit.jupiter.api.Test;

class JobsTest {
    private final Job job = new Job(1, LocalDate.of(2030, 3, 1), LocalDate.of(2030, 3, 4), false, Status.WAITING);

    @Test
    void keepsAddedJobs() {
        Jobs jobs = new Jobs();

        jobs.add(job);

        assertEquals(List.of(job), jobs.all());
    }

    @Test
    void jobNumbersAreUnique() {
        Jobs jobs = new Jobs();
        jobs.add(job);

        assertThrows(IllegalArgumentException.class, () -> jobs.add(job));
    }
}
