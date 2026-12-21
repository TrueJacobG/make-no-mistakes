import com.sun.source.tree.ArrayTypeTree;
import com.sun.source.tree.AnnotatedTypeTree;
import com.sun.source.tree.ClassTree;
import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.tree.IdentifierTree;
import com.sun.source.tree.ImportTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.ModifiersTree;
import com.sun.source.tree.ParameterizedTypeTree;
import com.sun.source.tree.Tree;
import com.sun.source.util.JavacTask;
import com.sun.source.util.TreeScanner;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;
import javax.tools.Diagnostic;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaFileObject;
import javax.tools.ToolProvider;

// Prints a hash of every method, constructor and remaining class declaration in the listed source
// files. It hashes javac's parse tree, so comments and formatting do not count. Nothing is run.
public final class Outline {
    public static void main(String[] args) throws Exception {
        Path staged = Path.of(args[0]);
        for (String line : Files.readAllLines(staged.resolve("outline"))) {
            String[] fields = line.split("\t", 2);
            List<String> found;
            try {
                found = outline(staged.resolve("main").resolve(fields[0]).resolve(fields[1]));
            } catch (Exception | StackOverflowError e) {
                found = null;
            }
            // A file without an `outlined` line is reported as not checked.
            if (found == null) continue;
            for (String member : found) System.out.println("member " + fields[0] + " " + member);
            System.out.println("outlined " + fields[0] + " " + fields[1]);
        }
    }

    // Returns null when the file does not parse cleanly.
    private static List<String> outline(Path file) throws Exception {
        var compiler = ToolProvider.getSystemJavaCompiler();
        var diagnostics = new DiagnosticCollector<JavaFileObject>();
        try (var manager = compiler.getStandardFileManager(diagnostics, null, StandardCharsets.UTF_8)) {
            var task = (JavacTask) compiler.getTask(Writer.nullWriter(), manager, diagnostics,
                    List.of("-proc:none", "-encoding", "UTF-8"), null, manager.getJavaFileObjects(file));
            List<String> found = new ArrayList<>();
            for (CompilationUnitTree unit : task.parse()) {
                String prefix = unit.getPackageName() == null ? "" : unit.getPackageName() + ".";
                if (!unit.getPackageAnnotations().isEmpty()) {
                    found.add(prefix + "package-info declarations "
                            + hash(unit.getPackageAnnotations(), "package", unit.getImports()));
                }
                for (Tree type : unit.getTypeDecls()) {
                    if (type instanceof ClassTree declared) {
                        outline(declared, prefix + declared.getSimpleName(), unit.getImports(), found);
                    }
                }
            }
            boolean broken = diagnostics.getDiagnostics().stream()
                    .anyMatch(d -> d.getKind() == Diagnostic.Kind.ERROR);
            return broken ? null : found;
        }
    }

    private static void outline(ClassTree type, String name, List<? extends ImportTree> imports,
            List<String> found) throws Exception {
        // Everything but methods and nested classes, which are listed on their own.
        List<Tree> rest = new ArrayList<>();
        rest.add(type.getModifiers());
        rest.addAll(type.getTypeParameters());
        if (type.getExtendsClause() != null) rest.add(type.getExtendsClause());
        rest.addAll(type.getImplementsClause());
        rest.addAll(type.getPermitsClause());
        for (Tree member : type.getMembers()) {
            if (member instanceof MethodTree method) {
                List<String> params = method.getParameters().stream()
                        .map(p -> simple(p.getType())).toList();
                found.add(name + " " + method.getName() + "(" + String.join(",", params) + ") "
                        + hash(List.of(method), "", imports));
            } else if (member instanceof ClassTree nested) {
                outline(nested, name + "$" + nested.getSimpleName(), imports, found);
            } else {
                rest.add(member);
            }
        }
        found.add(name + " declarations " + hash(rest, type.getKind().name(), imports));
    }

    // The imports that give the names used here their meaning belong to the hash, so pointing an
    // import elsewhere is a change while adding one for other code is not.
    private static String hash(List<? extends Tree> trees, String head, List<? extends ImportTree> imports)
            throws Exception {
        Set<String> used = new TreeSet<>();
        StringBuilder text = new StringBuilder(head);
        for (Tree tree : trees) {
            text.append('\n').append(tree);
            tree.accept(new TreeScanner<Void, Void>() {
                // Printed source loses some things, such as `- -x` against `--x` and the
                // annotations of enum constants, so node kinds and modifiers are added.
                @Override
                public Void scan(Tree node, Void unused) {
                    if (node != null) text.append(' ').append(node.getKind());
                    return super.scan(node, unused);
                }

                @Override
                public Void visitModifiers(ModifiersTree node, Void unused) {
                    text.append(' ').append(node);
                    return super.visitModifiers(node, unused);
                }

                @Override
                public Void visitIdentifier(IdentifierTree node, Void unused) {
                    used.add(node.getName().toString());
                    return super.visitIdentifier(node, unused);
                }
            }, null);
        }
        Set<String> lines = new TreeSet<>();
        for (ImportTree imported : imports) {
            String target = imported.getQualifiedIdentifier().toString();
            String last = target.substring(target.lastIndexOf('.') + 1);
            if (last.equals("*") || used.contains(last)) {
                lines.add((imported.isStatic() ? "static " : "") + target);
            }
        }
        text.append('\n').append(String.join("\n", lines));
        byte[] digest = MessageDigest.getInstance("SHA-256")
                .digest(text.toString().getBytes(StandardCharsets.UTF_8));
        return HexFormat.of().formatHex(digest, 0, 16);
    }

    // A parameter type as its last name without type arguments, which reflection can match.
    private static String simple(Tree type) {
        return switch (type) {
            case ParameterizedTypeTree generic -> simple(generic.getType());
            case ArrayTypeTree array -> simple(array.getType()) + "[]";
            case AnnotatedTypeTree annotated -> simple(annotated.getUnderlyingType());
            case MemberSelectTree select -> select.getIdentifier().toString();
            default -> type.toString();
        };
    }
}
