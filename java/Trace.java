package mnm.pilot;

import java.io.PrintStream;

// Loaded by the isolated runner. Never collect assertion inputs, messages or values.
public final class Trace {
    private static long[] completed;
    private static long[] failed;

    public static synchronized void init(int size) {
        completed = new long[size];
        failed = new long[size];
    }

    public static synchronized void passed(int index) { completed[index]++; }
    public static synchronized void failed(int index) { failed[index]++; }

    public static synchronized void dump(PrintStream out) {
        for (int i = 0; i < completed.length; i++) {
            out.printf("trace %d %d %d%n", i, completed[i], failed[i]);
        }
    }
}
