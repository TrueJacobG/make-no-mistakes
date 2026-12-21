import java.io.PrintStream;
import java.io.OutputStream;
import java.lang.reflect.*;
import java.nio.file.Files;
import java.nio.file.Path;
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
                    if (Modifier.isPublic(owner.getModifiers()) && Modifier.isPublic(method.getModifiers())
                            && Modifier.isStatic(method.getModifiers()) && params.length >= 1 && params.length <= 4
                            && Arrays.stream(params).allMatch(Probe::supports)
                            && (result.isEnum() || result == String.class || result.isPrimitive() && result != void.class)) {
                        String args = Arrays.stream(params).map(Probe::descriptor)
                                .collect(java.util.stream.Collectors.joining(","));
                        report.println("run " + name + " " + method.getName() + " " + args);
                    } else {
                        report.println("skip " + method);
                    }
                }
            }
        }
    }

    public static void main(String[] args) throws Exception {
        PrintStream report = System.out;
        System.setOut(new PrintStream(OutputStream.nullOutputStream()));
        System.setErr(System.out);
        if (args.length == 1) {
            inventory(report, Path.of(args[0]));
            return;
        }
        boolean reverse = args[3].equals("2");
        String[] names = args[2].split(",");
        Class<?>[] params = new Class<?>[names.length];
        for (int i = 0; i < names.length; i++) params[i] = parameter(names[i]);
        Method method = Class.forName(args[0]).getMethod(args[1], params);
        Class<?> type = method.getReturnType();
        if (!Modifier.isStatic(method.getModifiers()) ||
            !(type.isEnum() || type == String.class || type.isPrimitive() && type != void.class)) {
            throw new IllegalArgumentException();
        }
        boolean batch = args[4].equals("@cases");
        String[] rows = batch ? Files.readAllLines(Path.of(args[5])).toArray(String[]::new)
                              : Arrays.copyOfRange(args, 4, args.length);
        for (int j = 0; j < rows.length; j++) {
            int i = reverse ? rows.length - 1 - j : j;
            String[] fields = rows[i].split(",", -1);
            if (fields.length != params.length) throw new IllegalArgumentException();
            Object[] input = new Object[params.length];
            for (int k = 0; k < input.length; k++) input[k] = decode(params[k], fields[k]);
            String channel;
            String value;
            try {
                Object result = method.invoke(null, input);
                channel = result == null ? "null" : type.isEnum() ? "enum" : type.getName();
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
            report.println((batch ? Integer.toString(i) : rows[i]) + ":" + channel + ":" + encoded);
        }
    }
}
