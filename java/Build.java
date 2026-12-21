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

// Compiles each staged module against its libraries and the modules that already compiled, until
// nothing more does. This finds the order between modules without running any project build logic.
public final class Build {
    private static final JavaCompiler COMPILER = ToolProvider.getSystemJavaCompiler();

    public static void main(String[] args) throws Exception {
        Path staged = Path.of(args[0]);
        Path sources = staged.resolve("main");
        Path output = Path.of(args[1]);
        int count = 0;
        while (Files.isDirectory(sources.resolve(Integer.toString(count)))) count++;
        // Modules defining the same class would shadow each other at run time, so none of them is
        // used. Start over without them, so nothing stays compiled against one.
        Set<Integer> excluded = new TreeSet<>();
        List<Integer> compiled;
        Set<Integer> clashing;
        do {
            compiled = compileAll(staged, output, count, excluded);
            clashing = clashes(output, compiled);
            excluded.addAll(clashing);
        } while (!clashing.isEmpty());

        List<String> uncompiled = new ArrayList<>();
        for (int i = 0; i < count; i++) {
            if (!compiled.contains(i)) uncompiled.add("uncompiled " + i);
        }
        // Each module runs against its own classes, then its own library versions, then the other
        // modules. A library it uses as a published jar wins over the sources of that library.
        for (int module : compiled) {
            List<String> entries = new ArrayList<>(outputs(output, List.of(module)));
            entries.addAll(jars(staged, module));
            entries.addAll(outputs(output, compiled));
            Files.writeString(Path.of("classpath-" + module), String.join(":", entries));
        }
        Files.writeString(Path.of("classpath"), String.join(":", outputs(output, compiled)));
        Files.write(Path.of("compiled"), compiled.stream().map(String::valueOf).toList());
        Files.write(Path.of("uncompiled"), uncompiled);
        if (compiled.isEmpty()) System.exit(31);
    }

    private static List<Integer> compileAll(Path staged, Path output, int count, Set<Integer> excluded)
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
                Path module = staged.resolve("main").resolve(Integer.toString(i));
                List<String> entries = new ArrayList<>(jars(staged, i));
                entries.addAll(outputs(output, compiled));
                if (compile(module, target, String.join(":", entries))) {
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

    // The staged lists only exist when libraries were fetched.
    private static List<String> jars(Path staged, int module) throws Exception {
        Path list = staged.resolve("jars-" + module);
        if (!Files.exists(list)) return List.of();
        return Files.readAllLines(list).stream()
                .map(jar -> staged.resolve("jars").resolve(jar).toString())
                .toList();
    }

    private static List<String> outputs(Path output, List<Integer> modules) {
        return modules.stream().map(i -> output.resolve(i.toString()).toString()).toList();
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
        // An empty classpath would mean the working directory. Without a processor path, javac
        // would start plugins found on the classpath, letting a library run in this process.
        List<String> options = List.of("-d", target.toString(),
                "-classpath", classpath.isEmpty() ? "/nonexistent" : classpath,
                "-processorpath", "/nonexistent",
                "-proc:none", "-implicit:none", "-encoding", "UTF-8", "-nowarn");
        try (var files = Files.walk(module);
                var manager = COMPILER.getStandardFileManager(diagnostic -> {}, null, StandardCharsets.UTF_8)) {
            var units = manager.getJavaFileObjectsFromPaths(files.filter(Files::isRegularFile).sorted().toList());
            return COMPILER.getTask(Writer.nullWriter(), manager, diagnostic -> {}, options, null, units).call();
        }
    }
}
