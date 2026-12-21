import java.io.PrintStream;
import java.io.OutputStream;
import java.lang.reflect.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HexFormat;

// Only the isolated runner loads project classes. Keep the wire format bounded.
public final class Probe {
    private static String descriptor(Class<?> type) {
        if (!type.isEnum()) return type.getName();
        String names = Arrays.stream(type.getDeclaredFields()).filter(Field::isEnumConstant)
                .map(Field::getName).sorted().collect(java.util.stream.Collectors.joining("|"));
        return type.getName() + "=" + names;
    }

    private static boolean supports(Class<?> type) {
        return type == int.class || type == long.class || type == boolean.class
                || type == String.class || type.isEnum();
    }

    /** Every enum gets these two from the compiler, so they say nothing about the project. */
    private static boolean writtenByCompiler(Method method) {
        Class<?>[] params = method.getParameterTypes();
        return method.getDeclaringClass().isEnum()
                && (method.getName().equals("values") && params.length == 0
                        || method.getName().equals("valueOf") && Arrays.equals(params, new Class<?>[] {String.class}));
    }

    private static boolean returnsSupported(Class<?> result) {
        return result.isEnum() || result == String.class || result.isPrimitive() && result != void.class;
    }

    private static boolean safeName(String s) {
        if (s.isEmpty()) return false;
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c <= 0x20 || c == 0x7f || c == ',' || c == '=' || c == '|' || c == ':') {
                return false;
            }
        }
        return true;
    }

    private static boolean safeDescriptor(Class<?> type) {
        if (!safeName(type.getName())) return false;
        if (type.isEnum()) {
            for (Field f : type.getDeclaredFields()) {
                if (f.isEnumConstant() && !safeName(f.getName())) return false;
            }
        }
        return true;
    }

    private static boolean publiclyAccessible(Class<?> owner) {
        for (Class<?> type = owner; type != null; type = type.getEnclosingClass()) {
            if (!Modifier.isPublic(type.getModifiers())) return false;
        }
        return true;
    }

    /** Whether {@code new Owner()} is ordinary public code. */
    private static boolean constructible(Class<?> owner) {
        return !Modifier.isAbstract(owner.getModifiers()) && !owner.isEnum()
                && publiclyAccessible(owner)
                && Arrays.stream(owner.getConstructors()).anyMatch(c -> c.getParameterCount() == 0);
    }

    private static String descriptors(Class<?>[] params) {
        return Arrays.stream(params).map(Probe::descriptor)
                .collect(java.util.stream.Collectors.joining(","));
    }

    private static Class<?> parameter(String name) throws Exception {
        return switch (name) {
            case "int" -> int.class;
            case "long" -> long.class;
            case "boolean" -> boolean.class;
            default -> Class.forName(name, false, Probe.class.getClassLoader());
        };
    }

    private static Object decode(Class<?> type, String field) throws Exception {
        if (field.equals("~")) return null;
        if (type == int.class) return Integer.valueOf(field);
        if (type == long.class) return Long.valueOf(field);
        if (type == boolean.class) return Boolean.valueOf(field);
        String text = new String(HexFormat.of().parseHex(field.substring(1)), java.nio.charset.StandardCharsets.UTF_8);
        if (type == String.class) return text;
        for (Object constant : type.getEnumConstants()) {
            if (((Enum<?>) constant).name().equals(text)) return constant;
        }
        throw new IllegalArgumentException("Invalid enum value");
    }

    private static void inventory(PrintStream report, Path root) throws Exception {
        try (var files = Files.walk(root)) {
            for (Path file : files.filter(p -> p.toString().endsWith(".class")).sorted().toList()) {
                String name = root.relativize(file).toString().replace('/', '.');
                name = name.substring(0, name.length() - 6);
                if (name.endsWith("package-info") || name.equals("module-info")) continue;
                Class<?> owner = Class.forName(name, false, Probe.class.getClassLoader());
                Method[] methods = owner.getDeclaredMethods();
                Arrays.sort(methods, Comparator.comparing(Method::toString));
                for (Method method : methods) {
                    if (method.isSynthetic() || method.isBridge() || writtenByCompiler(method)) continue;
                    Class<?>[] params = method.getParameterTypes();
                    Class<?> result = method.getReturnType();
                    boolean callable = Modifier.isPublic(method.getModifiers()) && params.length <= 4
                            && safeName(name) && safeName(method.getName())
                            && Arrays.stream(params).allMatch(t -> supports(t) && safeDescriptor(t));
                    if (callable && Modifier.isStatic(method.getModifiers()) && params.length >= 1
                            && publiclyAccessible(owner) && returnsSupported(result)) {
                        report.println("run " + name + " " + method.getName() + " " + descriptors(params));
                    } else if (callable && !Modifier.isStatic(method.getModifiers())
                            && constructible(owner)
                            // Without state comparison, a void method with no input has next to nothing to show.
                            && (returnsSupported(result) || result == void.class && params.length >= 1)) {
                        report.println("new " + name + " " + method.getName() + " " + descriptors(params));
                    } else {
                        report.println("skip " + method.toString().replace('\r', ' ').replace('\n', ' '));
                    }
                }
            }
        }
    }

    public static void main(String[] args) throws Exception {
        String outPath = System.getProperty("mnm.out");
        OutputStream fileOut = outPath != null
                ? Files.newOutputStream(Path.of(outPath), StandardOpenOption.CREATE_NEW, StandardOpenOption.WRITE)
                : null;
        PrintStream report = fileOut != null
                ? new PrintStream(fileOut, false, StandardCharsets.UTF_8)
                : System.out;
        System.setOut(new PrintStream(OutputStream.nullOutputStream()));
        System.setErr(System.out);
        try {
            if (args.length == 1) {
                inventory(report, Path.of(args[0]));
                return;
            }
            boolean reverse = args[3].equals("2");
            String[] names = args[2].isEmpty() ? new String[0] : args[2].split(",");
            Class<?>[] params = new Class<?>[names.length];
            for (int i = 0; i < names.length; i++) params[i] = parameter(names[i]);
            Class<?> owner = Class.forName(args[0]);
            Method method = owner.getMethod(args[1], params);
            Class<?> type = method.getReturnType();
            boolean batch = args[4].equals("@cases");
            boolean instance = !Modifier.isStatic(method.getModifiers());
            if ((instance && !batch)
                    || (instance && !constructible(owner))
                    || (!returnsSupported(type) && !(instance && type == void.class && params.length >= 1))) {
                throw new IllegalArgumentException();
            }
            Constructor<?> constructor = instance ? owner.getConstructor() : null;
            String[] rows = batch ? Files.readAllLines(Path.of(args[5])).toArray(String[]::new)
                                  : Arrays.copyOfRange(args, 4, args.length);
            int written = 0;
            for (int j = 0; j < rows.length; j++) {
                int i = reverse ? rows.length - 1 - j : j;
                String[] fields = rows[i].split(",", -1);
                // A method without parameters has one row, and it is empty.
                if (params.length == 0 ? !rows[i].isEmpty() : fields.length != params.length) {
                    throw new IllegalArgumentException();
                }
                Object[] input = new Object[params.length];
                for (int k = 0; k < input.length; k++) input[k] = decode(params[k], fields[k]);
                // A fresh object per call. A constructor that throws ends the run: nothing to compare.
                Object receiver = instance ? constructor.newInstance() : null;
                String channel;
                String value;
                try {
                    Object result = method.invoke(receiver, input);
                    channel = type == void.class ? "void" : result == null ? "null" : type.isEnum() ? "enum" : type.getName();
                    value = result == null ? "" : result instanceof Enum<?> e ? type.getName() + "." + e.name() : result.toString();
                } catch (InvocationTargetException e) {
                    // A class that cannot load says nothing about the behavior of the method.
                    if (e.getCause() instanceof LinkageError && !(e.getCause() instanceof ExceptionInInitializerError)) {
                        throw e;
                    }
                    channel = "throw";
                    value = e.getCause().getClass().getName();
                }
                if (value.length() > 512) throw new IllegalArgumentException();
                StringBuilder encoded = new StringBuilder();
                for (int k = 0; k < value.length(); k++) {
                    encoded.append(HexFormat.of().toHexDigits(value.charAt(k)));
                }
                String line = (batch ? Integer.toString(i) : rows[i]) + ":" + channel + ":" + encoded;
                written += line.length() + 1;
                if (written > 1_850_000) throw new IllegalStateException("report limit");
                report.println(line);
            }
            report.flush();
        } finally {
            if (fileOut != null) report.close();
        }
    }
}
