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
    private static void inventory(PrintStream report) throws Exception {
        Path root = Path.of("build/classes/java/main");
        try (var files = Files.walk(root)) {
            for (Path file : files.filter(p -> p.toString().endsWith(".class")).sorted().toList()) {
                String name = root.relativize(file).toString().replace('/', '.');
                name = name.substring(0, name.length() - 6);
                if (name.endsWith("package-info") || name.equals("module-info")) continue;
                Class<?> owner = Class.forName(name, false, Probe.class.getClassLoader());
                Method[] methods = owner.getDeclaredMethods();
                Arrays.sort(methods, Comparator.comparing(Method::toString));
                for (Method method : methods) {
                    if (method.isSynthetic() || method.isBridge()) continue;
                    Class<?>[] params = method.getParameterTypes();
                    Class<?> result = method.getReturnType();
                    if (Modifier.isPublic(owner.getModifiers()) && Modifier.isPublic(method.getModifiers())
                            && Modifier.isStatic(method.getModifiers()) && params.length == 1
                            && (params[0] == int.class || params[0] == long.class)
                            && (result == String.class || result.isPrimitive() && result != void.class)) {
                        report.println("run " + name + " " + method.getName() + " " + params[0].getName());
                    } else {
                        report.println("skip " + method);
                    }
                }
            }
        }
        report.println("end");
    }

    public static void main(String[] args) throws Exception {
        PrintStream report = System.out;
        System.setOut(new PrintStream(OutputStream.nullOutputStream()));
        System.setErr(System.out);
        if (args.length == 0) {
            inventory(report);
            return;
        }
        boolean reverse = args[3].equals("2");
        boolean narrow = args[2].equals("int");
        Method method = Class.forName(args[0]).getMethod(args[1], narrow ? int.class : long.class);
        Class<?> type = method.getReturnType();
        if (!Modifier.isStatic(method.getModifiers()) ||
            !(type == String.class || type.isPrimitive() && type != void.class)) {
            throw new IllegalArgumentException();
        }
        for (int j = 4; j < args.length; j++) {
            int i = reverse ? args.length + 3 - j : j;
            Object input;
            if (narrow) input = Integer.valueOf(args[i]);
            else input = Long.valueOf(args[i]);
            String channel;
            String value;
            try {
                Object result = method.invoke(null, input);
                channel = result == null ? "null" : type.getName();
                value = result == null ? "" : result.toString();
            } catch (InvocationTargetException e) {
                channel = "throw";
                value = e.getCause().getClass().getName();
            }
            if (value.length() > 512) throw new IllegalArgumentException();
            StringBuilder encoded = new StringBuilder();
            for (int k = 0; k < value.length(); k++) {
                encoded.append(HexFormat.of().toHexDigits(value.charAt(k)));
            }
            report.println(args[i] + ":" + channel + ":" + encoded);
        }
    }
}
