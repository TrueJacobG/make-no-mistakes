import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import org.junit.Test;
import org.junit.runner.JUnitCore;
import org.junit.runner.Result;

// Runs only inside the offline container. Never forward test output or messages.
public final class TestRun {
    public static void main(String[] args) throws Exception {
        PrintStream report = System.out;
        mnm.pilot.Trace.init(Integer.parseInt(args[1]));
        System.setOut(new PrintStream(OutputStream.nullOutputStream()));
        System.setErr(new PrintStream(OutputStream.nullOutputStream()));
        Path root = Path.of(args[0]);
        var classes = new ArrayList<Class<?>>();
        try (var files = Files.walk(root)) {
            for (Path file : files.filter(p -> p.toString().endsWith(".class")).sorted().toList()) {
                String path = root.relativize(file).toString();
                if (path.endsWith("package-info.class")) continue;
                String name = path.substring(0, path.length() - 6).replace('/', '.');
                Class<?> type = Class.forName(name, false, TestRun.class.getClassLoader());
                if (Arrays.stream(type.getDeclaredMethods()).anyMatch(m -> m.isAnnotationPresent(Test.class))) {
                    classes.add(type);
                }
            }
        }
        Result result = JUnitCore.runClasses(classes.toArray(Class<?>[]::new));
        report.printf("junit4 %d %d %d %d%n", result.getRunCount(), result.getFailureCount(),
                result.getIgnoreCount(), result.getAssumptionFailureCount());
        mnm.pilot.Trace.dump(report);
    }
}
