import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import javax.tools.JavaCompiler;
import javax.tools.ToolProvider;

// Compiles each staged module against the ones that already compiled, until nothing more does.
// This finds the order between modules without running any project build logic.
public final class Build {
    private static final JavaCompiler COMPILER = ToolProvider.getSystemJavaCompiler();

    public static void main(String[] args) throws Exception {
        Path sources = Path.of(args[0]);
        Path output = Path.of(args[1]);
        int count = 0;
        while (Files.isDirectory(sources.resolve(Integer.toString(count)))) count++;
        // Modules defining the same class would shadow each other at run time, so none of them is
        // used. Start over without them, so nothing stays compiled against one.
        Set<Integer> excluded = new TreeSet<>();
        List<Integer> compiled;
        Set<Integer> clashing;
        do {
            compiled = compileAll(sources, output, count, excluded);
            clashing = clashes(output, compiled);
            excluded.addAll(clashing);
        } while (!clashing.isEmpty());

        List<String> uncompiled = new ArrayList<>();
        for (int i = 0; i < count; i++) {
            if (!compiled.contains(i)) uncompiled.add("uncompiled " + i);
        }
        Files.writeString(Path.of("classpath"), classpath(output, compiled));
        Files.write(Path.of("uncompiled"), uncompiled);
        if (compiled.isEmpty()) System.exit(31);
    }

    private static List<Integer> compileAll(Path sources, Path output, int count, Set<Integer> excluded)
            throws Exception {
        List<Integer> compiled = new ArrayList<>();
        Map<Integer, Integer> tried = new HashMap<>();
        for (boolean progress = true; progress; ) {
            progress = false;
            for (int i = 0; i < count; i++) {
                // Retrying only makes sense once there is something new to compile against.
                if (excluded.contains(i) || compiled.contains(i)
                        || Integer.valueOf(compiled.size()).equals(tried.put(i, compiled.size()))) {
                    continue;
                }
                Path target = output.resolve(Integer.toString(i));
                empty(target);
                if (compile(sources.resolve(Integer.toString(i)), target, classpath(output, compiled))) {
                    compiled.add(i);
                    progress = true;
                }
            }
        }
        return compiled;
    }

    private static Set<Integer> clashes(Path output, List<Integer> compiled) throws Exception {
        Map<Path, Integer> owners = new HashMap<>();
        Set<Integer> clashing = new TreeSet<>();
        for (int module : compiled) {
            Path root = output.resolve(Integer.toString(module));
            try (var files = Files.walk(root)) {
                for (Path file : files.filter(p -> p.toString().endsWith(".class")).toList()) {
                    if (file.endsWith("package-info.class")) continue;
                    Integer other = owners.putIfAbsent(root.relativize(file), module);
                    if (other != null) {
                        clashing.add(other);
                        clashing.add(module);
                    }
                }
            }
        }
        return clashing;
    }

    private static String classpath(Path output, List<Integer> compiled) {
        return String.join(":", compiled.stream().map(i -> output.resolve(i.toString()).toString()).toList());
    }

    // Drops class files left by an earlier attempt. javac creates no directory for a module
    // without classes, so the directory is made here.
    private static void empty(Path directory) throws Exception {
        Files.createDirectories(directory);
        try (var files = Files.walk(directory)) {
            for (Path file : files.sorted(Comparator.reverseOrder()).toList()) {
                if (!file.equals(directory)) Files.delete(file);
            }
        }
    }

    private static boolean compile(Path module, Path target, String classpath) throws Exception {
        // An empty classpath would mean the working directory.
        List<String> options = List.of("-d", target.toString(),
                "-classpath", classpath.isEmpty() ? "/nonexistent" : classpath,
                "-proc:none", "-implicit:none", "-encoding", "UTF-8", "-nowarn");
        try (var files = Files.walk(module);
                var manager = COMPILER.getStandardFileManager(diagnostic -> {}, null, StandardCharsets.UTF_8)) {
            var units = manager.getJavaFileObjectsFromPaths(files.filter(Files::isRegularFile).sorted().toList());
            return COMPILER.getTask(Writer.nullWriter(), manager, diagnostic -> {}, options, null, units).call();
        }
    }
}
