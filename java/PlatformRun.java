import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.file.Path;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import org.junit.platform.engine.discovery.DiscoverySelectors;
import org.junit.platform.engine.support.descriptor.MethodSource;
import org.junit.platform.launcher.TestExecutionListener;
import org.junit.platform.launcher.TestIdentifier;
import org.junit.platform.launcher.core.LauncherDiscoveryRequestBuilder;
import org.junit.platform.launcher.core.LauncherFactory;
import org.junit.platform.launcher.listeners.SummaryGeneratingListener;

// Numeric summaries only. A parameterized test can run many times per source method.
public final class PlatformRun {
    public static void main(String[] args) throws Exception {
        PrintStream report = System.out;
        mnm.pilot.Trace.init(Integer.parseInt(args[1]));
        System.setOut(new PrintStream(OutputStream.nullOutputStream()));
        System.setErr(new PrintStream(OutputStream.nullOutputStream()));
        // One test, as Class#method, or every test under the root.
        var selector = args.length > 2 && !args[2].isEmpty()
                ? DiscoverySelectors.selectMethod(args[2])
                : DiscoverySelectors.selectClasspathRoots(Set.of(Path.of(args[0]).toAbsolutePath())).get(0);
        var request = LauncherDiscoveryRequestBuilder.request().selectors(selector).build();
        var summary = new SummaryGeneratingListener();
        Set<String> methods = ConcurrentHashMap.newKeySet();
        var started = new TestExecutionListener() {
            @Override public void executionStarted(TestIdentifier id) {
                if (id.isTest() && id.getSource().orElse(null) instanceof MethodSource method) {
                    methods.add(method.getClassName() + "#" + method.getMethodName());
                }
            }
        };
        try (var session = LauncherFactory.openSession()) {
            session.getLauncher().execute(request, summary, started);
        }
        var result = summary.getSummary();
        report.printf("junit5 %d %d %d %d %d %d %d%n", result.getTestsStartedCount(),
                result.getTestsFailedCount(), result.getTestsSkippedCount(),
                result.getTestsAbortedCount(), methods.size(), result.getContainersFailedCount(),
                result.getContainersAbortedCount() + result.getContainersSkippedCount());
        mnm.pilot.Trace.dump(report);
    }
}
