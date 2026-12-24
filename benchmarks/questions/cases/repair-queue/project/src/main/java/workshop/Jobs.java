package workshop;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

public final class Jobs {
    private final Map<Integer, Job> byNumber = new LinkedHashMap<>();

    public void add(Job job) {
        if (byNumber.putIfAbsent(job.number(), job) != null) {
            throw new IllegalArgumentException("Job number already used: " + job.number());
        }
    }

    /** All jobs, in the order they were added. */
    public List<Job> all() {
        return List.copyOf(byNumber.values());
    }
}
