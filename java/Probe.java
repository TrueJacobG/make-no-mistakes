import java.io.PrintStream;
import java.io.OutputStream;
import java.lang.invoke.MethodType;
import java.lang.reflect.*;
import java.math.BigDecimal;
import java.math.BigInteger;
import java.nio.ByteBuffer;
import java.nio.InvalidMarkException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HexFormat;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.OptionalDouble;
import java.util.OptionalInt;
import java.util.OptionalLong;
import java.util.Set;
import java.util.SortedMap;
import java.util.SortedSet;
import java.util.TreeMap;
import java.util.UUID;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicReference;

// Only the isolated runner loads project classes. Keep the wire format bounded.
public final class Probe {
    /** What each value of a `List` or `Set` input is built as. Null when this is not one. */
    private static Class<?> element(Type type) {
        if (type instanceof ParameterizedType generic
                && (generic.getRawType() == List.class || generic.getRawType() == Set.class
                        || generic.getRawType() == java.util.Collection.class)
                && generic.getActualTypeArguments()[0] instanceof Class<?> element) {
            return element;
        }
        return null;
    }

    /** The parameter types, keeping the type argument of those that can be passed as a list. */
    private static Type[] types(Executable member) {
        Class<?>[] erased = member.getParameterTypes();
        Type[] out = Arrays.copyOf(erased, erased.length, Type[].class);
        try {
            Type[] generic = member.getGenericParameterTypes();
            // They differ in number when the compiler adds parameters that no source declares.
            for (int i = 0; generic.length == erased.length && i < erased.length; i++) {
                if (element(generic[i]) != null) out[i] = generic[i];
            }
        } catch (RuntimeException | LinkageError e) {
            return out;
        }
        return out;
    }

    private static String descriptor(Type declared) {
        if (!(declared instanceof Class<?> type)) {
            Type raw = ((ParameterizedType) declared).getRawType();
            return ((Class<?>) raw).getName() + "<" + descriptor(element(declared)) + ">";
        }
        if (type == byte[].class) return "byte[]";
        Constructor<?> built = builder(type);
        if (built != null) {
            return type.getName() + "(" + Arrays.stream(types(built)).map(Probe::descriptor)
                    .collect(java.util.stream.Collectors.joining(";")) + ")";
        }
        if (!type.isEnum()) return type.getName();
        String names = Arrays.stream(type.getDeclaredFields()).filter(Field::isEnumConstant)
                .map(Field::getName).sorted().collect(java.util.stream.Collectors.joining("|"));
        return type.getName() + "=" + names;
    }

    private static final Set<Class<?>> BOXES = Set.of(Boolean.class, Byte.class, Character.class,
            Short.class, Integer.class, Long.class, Float.class, Double.class);

    /** Values of the JDK that are written as their text, and built back from it. */
    private static final Set<Class<?>> VALUES = Set.of(BigDecimal.class, java.time.LocalDate.class,
            java.time.LocalDateTime.class, java.time.Instant.class, java.time.YearMonth.class);

    /** A type whose value the helper can write back to the wire. */
    private static boolean returns(Class<?> type) {
        return type.isPrimitive() && type != void.class || BOXES.contains(type)
                || type == String.class || type.isEnum() || VALUES.contains(type);
    }

    /** An object of the project or a library. Its result is compared by what its fields hold. */
    private static boolean object(Class<?> type) {
        return !type.isPrimitive() && !type.isArray() && !type.isEnum() && !type.getModule().isNamed();
    }

    /** The JDK containers a method can hand back. */
    private static final Set<Class<?>> CONTAINERS = Set.of(java.util.Collection.class, List.class, Set.class,
            Map.class, Optional.class, OptionalInt.class, OptionalLong.class, OptionalDouble.class);

    /** A result that is compared by what it holds. */
    private static boolean held(Class<?> type) {
        return object(type) || CONTAINERS.contains(type);
    }

    private static boolean compared(Class<?> type) {
        return returns(type) || held(type);
    }

    /** Which of two classes List.of and its like return only says how many the container holds. */
    private static String kind(Class<?> type) {
        String name = type.getName();
        return name.startsWith("java.util.ImmutableCollections$") ? name.replaceFirst("(12|1|N)$", "") : name;
    }

    /** An argument a call may write into, so it is read again after the call. */
    private static boolean buffer(Class<?> type) {
        return type == byte[].class || type == ByteBuffer.class;
    }

    /** A type the helper can build from the wire. */
    private static boolean supports(Type type) {
        if (type instanceof Class<?> c) return returns(c) || buffer(c) || builder(c) != null;
        Class<?> element = element(type);
        return element != null && (returns(element) || builder(element) != null);
    }

    /** Whether a constructor may take this type for an object that is `depth` deep. */
    private static boolean part(Type type, int depth) {
        Class<?> value = type instanceof Class<?> c ? c : element(type);
        return value != null && (returns(value) || depth > 1 && builder(value, depth - 1) != null)
                && safeDescriptor(value);
    }

    /** How many values a constructor or a method may take. */
    private static final int MAX_VALUES = 8;

    /** How many objects deep an input may be built. */
    private static final int MAX_DEPTH = 3;

    /**
     * The constructor that builds an object input. It takes plain values, or objects that can be
     * built with fewer levels, so building always ends. Null when there is none, or when the
     * object's fields could not be read afterwards.
     */
    private static Constructor<?> builder(Class<?> type) {
        for (int depth = 1; depth <= MAX_DEPTH; depth++) {
            Constructor<?> found = builder(type, depth);
            if (found != null) return found;
        }
        return null;
    }

    private static Constructor<?> builder(Class<?> type, int depth) {
        if (!object(type) || Modifier.isAbstract(type.getModifiers())) return null;
        try {
            if (!publiclyAccessible(type) || type.isMemberClass() && !Modifier.isStatic(type.getModifiers())) {
                return null;
            }
            for (Class<?> c = type; c != Object.class && c != Record.class; c = c.getSuperclass()) {
                if (c.getModule().isNamed()) return null;
            }
            return Arrays.stream(type.getConstructors())
                    .filter(c -> c.getParameterCount() <= MAX_VALUES
                            && Arrays.stream(types(c)).allMatch(t -> part(t, depth)))
                    .min(Comparator.<Constructor<?>>comparingInt(c -> tier(types(c)))
                            .thenComparingInt(Constructor::getParameterCount)
                            .thenComparing(c -> descriptors(types(c))))
                    .orElse(null);
        } catch (LinkageError e) {
            return null;
        }
    }

    /** Every enum gets these two from the compiler, so they say nothing about the project. */
    private static boolean writtenByCompiler(Method method) {
        Class<?>[] params = method.getParameterTypes();
        return method.getDeclaringClass().isEnum()
                && (method.getName().equals("values") && params.length == 0
                        || method.getName().equals("valueOf") && Arrays.equals(params, new Class<?>[] {String.class}));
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

    private static boolean safeDescriptor(Type declared) {
        if (!(declared instanceof Class<?> type)) return safeDescriptor(element(declared));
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

    private static String descriptors(Type[] params) {
        return Arrays.stream(params).map(Probe::descriptor)
                .collect(java.util.stream.Collectors.joining(","));
    }

    private static Class<?> parameter(String name) throws Exception {
        return switch (name) {
            case "int" -> int.class;
            case "long" -> long.class;
            case "boolean" -> boolean.class;
            case "byte" -> byte.class;
            case "char" -> char.class;
            case "short" -> short.class;
            case "float" -> float.class;
            case "double" -> double.class;
            case "byte[]" -> byte[].class;
            default -> Class.forName(name, false, Probe.class.getClassLoader());
        };
    }

    /** One value of a row. {@code earlier} holds what the earlier calls of a scenario returned. */
    private static Object decode(Type declared, String field, List<Object> earlier) throws Exception {
        if (field.equals("~")) return null;
        if (field.startsWith("r")) return referenced(declared, field, earlier);
        if (!(declared instanceof Class<?> type)) return decodeValues((ParameterizedType) declared, field, earlier);
        Constructor<?> built = builder(type);
        if (built != null) {
            Type[] params = types(built);
            // "o" and the arguments. An object inside another one is "n", the class, then its
            // arguments in brackets.
            String open = "n" + type.getName() + "[";
            boolean named = field.startsWith(open) && field.endsWith("]");
            if (!named && !field.startsWith("o")) throw new IllegalArgumentException();
            List<String> parts = parts(
                    named ? field.substring(open.length(), field.length() - 1) : field.substring(1));
            if (parts.size() != params.length) throw new IllegalArgumentException();
            Object[] arguments = new Object[params.length];
            for (int i = 0; i < params.length; i++) arguments[i] = decode(params[i], parts.get(i), earlier);
            return built.newInstance(arguments);
        }
        if (buffer(type)) {
            // "b" and the bytes, then "@position/limit" for a buffer that does not span them all.
            int at = field.indexOf('@');
            byte[] raw = HexFormat.of().parseHex(field, 1, at < 0 ? field.length() : at);
            if (type == byte[].class) return raw;
            ByteBuffer wrapped = ByteBuffer.wrap(raw);
            if (at >= 0) {
                String[] bounds = field.substring(at + 1).split("/");
                wrapped.limit(Integer.parseInt(bounds[1])).position(Integer.parseInt(bounds[0]));
            }
            return wrapped;
        }
        // Numbers arrive as written. Text, including NaN and the infinities, arrives as hex.
        String text = field.startsWith("x")
                ? new String(HexFormat.of().parseHex(field.substring(1)), StandardCharsets.UTF_8)
                : field;
        Class<?> boxed = MethodType.methodType(type).wrap().returnType();
        if (boxed == Boolean.class) return Boolean.valueOf(text);
        if (boxed == Byte.class) return Byte.valueOf(text);
        if (boxed == Short.class) return Short.valueOf(text);
        if (boxed == Integer.class) return Integer.valueOf(text);
        if (boxed == Long.class) return Long.valueOf(text);
        if (boxed == Float.class) return Float.valueOf(text);
        if (boxed == Double.class) return Double.valueOf(text);
        if (boxed == Character.class && text.length() == 1) return text.charAt(0);
        // Text always arrives as hex, so a number is never read as a string.
        if (type == String.class && field.startsWith("x")) return text;
        if (type == BigDecimal.class) return new BigDecimal(text);
        if (type == java.time.LocalDate.class) return java.time.LocalDate.parse(text);
        if (type == java.time.LocalDateTime.class) return java.time.LocalDateTime.parse(text);
        if (type == java.time.Instant.class) return java.time.Instant.parse(text);
        if (type == java.time.YearMonth.class) return java.time.YearMonth.parse(text);
        if (type.isEnum()) {
            for (Object constant : type.getEnumConstants()) {
                if (((Enum<?>) constant).name().equals(text)) return constant;
            }
        }
        throw new IllegalArgumentException("Invalid value");
    }

    /** "l", then the values in brackets. */
    private static Object decodeValues(ParameterizedType type, String field, List<Object> earlier)
            throws Exception {
        if (!field.startsWith("l[") || !field.endsWith("]")) throw new IllegalArgumentException();
        java.util.Collection<Object> values = type.getRawType() == Set.class
                ? new java.util.LinkedHashSet<>() : new ArrayList<>();
        for (String part : parts(field.substring(2, field.length() - 1))) {
            values.add(decode(element(type), part, earlier));
        }
        return values;
    }

    /** Why a scenario did not get to the call it is about. */
    private static final class Unreached extends Exception {
        Unreached(String why) {
            super(why);
        }
    }

    /** "r", the number of an earlier call, and after "." a field of what that call returned. */
    private static Object referenced(Type declared, String field, List<Object> earlier) throws Exception {
        int dot = field.indexOf('.');
        Object value = earlier.get(Integer.parseInt(field.substring(1, dot < 0 ? field.length() : dot)));
        if (value instanceof Optional<?> optional) value = optional.orElse(null);
        if (dot >= 0) value = read(value, field.substring(dot + 1));
        Class<?> type = declared instanceof Class<?> c ? c
                : (Class<?>) ((ParameterizedType) declared).getRawType();
        if (value == null ? type.isPrimitive()
                : !MethodType.methodType(type).wrap().returnType().isInstance(value)) {
            throw new Unreached("what an earlier call returned is not a " + type.getName());
        }
        return value;
    }

    /** A field of a returned object, read without calling its methods. */
    private static Object read(Object value, String name) throws Exception {
        Class<?> c = value == null || value.getClass().getModule().isNamed() ? null : value.getClass();
        for (; c != null && !c.getModule().isNamed(); c = c.getSuperclass()) {
            for (Field field : c.getDeclaredFields()) {
                if (field.getName().equals(name) && !Modifier.isStatic(field.getModifiers())) {
                    field.setAccessible(true);
                    return field.get(value);
                }
            }
        }
        throw new Unreached("what an earlier call returned has no field " + name);
    }

    /**
     * Makes the earlier calls of a scenario, each "on=name=types=arguments", and returns what they
     * returned. "on" is "-" for the object itself, the place of a constructor argument, or "r" for
     * what an earlier call returned, written like such a value. Types of "?" leave the method to its
     * name and values.
     */
    private static List<Object> earlierCalls(String[] calls, int count, Object receiver, Object[] built,
            List<Integer> idle) throws Exception {
        List<Object> results = new ArrayList<>();
        for (int n = 0; n < count; n++) {
            // A call on a returned object may change only that object, which is no call to drop.
            Object[] returned = results.toArray();
            Map<String, String> held = snapshot(receiver, returned, built);
            String[] call = calls[n].split("=", -1);
            if (call.length != 4) throw new IllegalArgumentException();
            String name = "earlier call " + (n + 1) + " (" + call[1] + ")";
            Object target = call[0].equals("-") ? receiver
                    : call[0].startsWith("r") ? referenced(Object.class, call[0], results)
                    : built[Integer.parseInt(call[0])];
            if (target == null) throw new Unreached(name + " has no object to go to");
            String[] values = call[3].isEmpty() ? new String[0] : call[3].split(",", -1);
            Method found = null;
            Object[] arguments = null;
            String refused = "no public method takes these values";
            for (Method method : target.getClass().getMethods()) {
                if (!method.getName().equals(call[1]) || method.getParameterCount() != values.length
                        || method.getDeclaringClass() == Object.class || method.isBridge()
                        || Modifier.isStatic(method.getModifiers())
                        || !call[2].equals("?") && !call[2].equals(Arrays.stream(method.getParameterTypes())
                                .map(Class::getTypeName)
                                .collect(java.util.stream.Collectors.joining(",")))) {
                    continue;
                }
                Object[] given = new Object[values.length];
                try {
                    Type[] declared = types(method);
                    for (int k = 0; k < values.length; k++) given[k] = decode(declared[k], values[k], results);
                } catch (Exception e) {
                    refused = e instanceof Unreached ? e.getMessage() : "an argument could not be built";
                    continue;
                }
                if (found != null) throw new Unreached(name + " fits more than one method, give its types");
                found = method;
                arguments = given;
            }
            if (found == null) throw new Unreached(name + ": " + refused);
            found.setAccessible(true);
            Object made;
            try {
                made = found.invoke(target, arguments);
            } catch (InvocationTargetException e) {
                if (e.getCause() instanceof LinkageError && !(e.getCause() instanceof ExceptionInInitializerError)) {
                    throw e;
                }
                throw new Unreached(name + " threw " + e.getCause().getClass().getName());
            }
            if (held.equals(snapshot(receiver, returned, built))) idle.add(n);
            results.add(made);
        }
        return results;
    }

    /** The values between the ";" that are not inside brackets. */
    private static List<String> parts(String text) {
        List<String> out = new ArrayList<>();
        int depth = 0;
        int start = 0;
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            if (c == '[') depth++;
            if (c == ']') depth--;
            if (c == ';' && depth == 0) {
                out.add(text.substring(start, i));
                start = i + 1;
            }
        }
        if (!text.isEmpty()) out.add(text.substring(start));
        return out;
    }

    private static boolean safeFieldLabel(String s) {
        if (s.isEmpty()) return false;
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c < 0x21 || c > 0x7e || c == ',' || c == ':' || c == '?') {
                return false;
            }
        }
        return true;
    }

    private record FieldSlot(String label, Field field, boolean unsafe) {}

    private static List<FieldSlot> instanceFields(Class<?> owner) {
        List<FieldSlot> raw = new ArrayList<>();
        for (Class<?> c = owner; c != null && c != Object.class && c != Enum.class; c = c.getSuperclass()) {
            for (Field f : c.getDeclaredFields()) {
                if (Modifier.isStatic(f.getModifiers())) continue;
                String label = c == owner ? f.getName() : c.getName() + "#" + f.getName();
                raw.add(new FieldSlot(label, f, false));
            }
        }
        raw.sort(Comparator.comparing(FieldSlot::label)
                .thenComparing(s -> s.field().getDeclaringClass().getName()));
        List<FieldSlot> out = new ArrayList<>(raw.size());
        Set<String> seen = new java.util.HashSet<>();
        for (int i = 0; i < raw.size(); i++) {
            FieldSlot slot = raw.get(i);
            boolean bad = !safeFieldLabel(slot.label()) || !seen.add(slot.label());
            String label = bad ? "#unsafe_" + i : slot.label();
            while (bad && !seen.add(label)) label = label + "_";
            out.add(new FieldSlot(label, slot.field(), bad));
        }
        return out;
    }

    /** The static fields a call could change: all but constants, of the class and its superclasses. */
    private static List<Field> staticFields(Class<?> owner) {
        List<Field> out = new ArrayList<>();
        for (Class<?> c = owner; c != null && !c.getModule().isNamed(); c = c.getSuperclass()) {
            for (Field f : c.getDeclaredFields()) {
                Class<?> t = f.getType();
                if (!Modifier.isStatic(f.getModifiers()) || f.isSynthetic()) continue;
                if (Modifier.isFinal(f.getModifiers()) && (t.isPrimitive() || t == String.class || t.isEnum()
                        || t.getModule().isNamed() && (Number.class.isAssignableFrom(t)
                        || t == Boolean.class || t == Character.class))) continue;
                out.add(f);
            }
        }
        out.sort(Comparator.comparing((Field f) -> f.getDeclaringClass().getName()).thenComparing(Field::getName));
        return out;
    }

    private record StaticValue(Object held, String digest, Set<String> layouts) {}

    private static List<StaticValue> staticState(List<Field> fields) {
        List<StaticValue> out = new ArrayList<>(fields.size());
        for (Field field : fields) {
            Object held = null;
            String digest = "?";
            Set<String> layouts = new java.util.TreeSet<>();
            try {
                field.setAccessible(true);
                held = field.get(null);
                StateHash hasher = new StateHash(0, new int[] {0}, new IdentityHashMap<>(),
                        new IdentityHashMap<>(), new int[] {0}, new int[] {0}, null, layouts);
                if (hasher.value(held, 0)) digest = HexFormat.of().formatHex(hasher.digest(), 0, 16);
            } catch (RuntimeException | IllegalAccessException | LinkageError e) {
                digest = "?";
            }
            out.add(new StaticValue(held, digest, layouts));
        }
        return out;
    }

    /** What a call left in the static fields it changed, "unread" when that cannot be told, or "". */
    private static String staticWrites(List<Field> fields, List<StaticValue> before) throws Exception {
        List<StaticValue> after = staticState(fields);
        StringBuilder held = new StringBuilder();
        StringBuilder layout = new StringBuilder();
        for (int i = 0; i < fields.size(); i++) {
            StaticValue old = before.get(i);
            StaticValue now = after.get(i);
            layout.append(fields.get(i).getName()).append(now.layouts()).append(';');
            boolean unreadable = old.digest().equals("?") || now.digest().equals("?");
            // What cannot be read is only seen to change when the field is given another object.
            if (unreadable ? old.held() == now.held() : old.digest().equals(now.digest())) continue;
            if (unreadable) return "unread";
            held.append(fields.get(i).getName()).append('=').append(now.digest()).append(';');
        }
        if (held.isEmpty()) return "";
        byte[] digest = java.security.MessageDigest.getInstance("SHA-256")
                .digest(held.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));
        return HexFormat.of().formatHex(digest, 0, 16) + "/" + StateHash.shortHash(layout.toString());
    }

    /** Adds what was left in static fields to the list of writes, after the inputs. */
    private static String withStatic(String writes, String statics) {
        if (statics.isEmpty()) return writes;
        return (writes.isEmpty() ? ":@" : writes + ",") + "s=" + statics;
    }

    private static String digestField(
            Object receiver,
            int fieldIndex,
            FieldSlot slot,
            IdentityHashMap<Object, Long> seen,
            IdentityHashMap<Object, Boolean> unorderedObjects) {
        if (slot.unsafe()) return "?";
        Object value;
        try {
            slot.field().setAccessible(true);
            value = slot.field().get(receiver);
        } catch (RuntimeException | IllegalAccessException e) {
            return "?";
        }
        try {
            IdentityHashMap<Object, Long> localSeen = new IdentityHashMap<>(seen);
            IdentityHashMap<Object, Boolean> localUnordered = new IdentityHashMap<>(unorderedObjects);
            StateHash hasher = new StateHash(fieldIndex, new int[] {0}, localSeen, localUnordered, new int[] {0}, new int[] {0}, null, null);
            if (!hasher.value(value, 0)) return "?";
            seen.clear();
            seen.putAll(localSeen);
            unorderedObjects.clear();
            unorderedObjects.putAll(localUnordered);
            return HexFormat.of().formatHex(hasher.digest(), 0, 16);
        } catch (RuntimeException e) {
            return "?";
        }
    }

    private static String stateDigests(Object receiver, List<FieldSlot> slots, Object[] first, Object[] second) {
        // Seed `receiver` once across all fields with per-field back-reference IDs so aliasing
        // is preserved without earlier edits or failures corrupting later fields.
        IdentityHashMap<Object, Long> seen = known(receiver, first, second);
        IdentityHashMap<Object, Boolean> unorderedObjects = new IdentityHashMap<>();
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < slots.size(); i++) {
            if (i > 0) sb.append(',');
            sb.append(digestField(receiver, i, slots.get(i), seen, unorderedObjects));
        }
        return sb.toString();
    }

    /** The objects the caller already holds, so that handing one back differs from a copy of it. */
    private static IdentityHashMap<Object, Long> known(Object receiver, Object[] first, Object[] second) {
        IdentityHashMap<Object, Long> seen = new IdentityHashMap<>();
        if (receiver != null) seen.put(receiver, -1L);
        long argument = -2L;
        for (Object[] inputs : new Object[][] {first, second}) {
            for (Object input : inputs) {
                if (input instanceof byte[] || builtObject(input)) seen.put(input, argument);
                if (input instanceof ByteBuffer buffer) {
                    seen.put(buffer, argument);
                    if (buffer.hasArray()) seen.put(buffer.array(), argument);
                }
                argument--;
            }
        }
        return seen;
    }

    /** Adds the containers the receiver keeps, so that handing one out differs from a copy of it. */
    private static IdentityHashMap<Object, Long> own(IdentityHashMap<Object, Long> seen, Object receiver,
            List<FieldSlot> slots) {
        if (receiver == null) return seen;
        for (FieldSlot slot : slots) {
            try {
                slot.field().setAccessible(true);
                Object held = slot.field().get(receiver);
                if (held instanceof java.util.Collection<?> || held instanceof Map<?, ?>) {
                    seen.putIfAbsent(held, -1000L - Integer.toUnsignedLong(slot.label().hashCode()));
                }
            } catch (RuntimeException | IllegalAccessException e) {
                // A field that cannot be read is reported by the state comparison.
            }
        }
        return seen;
    }

    /**
     * The class of a returned object, a hash of the fields of each class inside it, and a digest of
     * what they hold. A digest of "?" means it could not be read.
     */
    private static String returned(Object result, Class<?> declared, IdentityHashMap<Object, Long> seen) {
        Class<?> cls = result instanceof Enum<?> e ? e.getDeclaringClass() : result.getClass();
        // The names of these change between runs or with unrelated edits.
        if (cls.isHidden() || Proxy.isProxyClass(cls) || cls.isAnonymousClass() || cls.isLocalClass()) {
            return declared.getName() + " - ?";
        }
        String unread = kind(cls) + " - ?";
        try {
            Set<String> layouts = new java.util.TreeSet<>();
            StateHash hasher = new StateHash(0, new int[] {0}, seen, new IdentityHashMap<>(),
                    new int[] {0}, new int[] {0}, null, layouts);
            if (!hasher.value(result, 0)) return unread;
            String layout = layouts.isEmpty() ? "-" : String.join(",", layouts);
            String text = kind(cls) + " " + layout + " " + HexFormat.of().formatHex(hasher.digest(), 0, 16);
            // The wire takes at most 512 characters for a result.
            return text.length() <= 512 ? text : unread;
        } catch (RuntimeException | LinkageError e) {
            // A field may name a class that is not on the classpath.
            return unread;
        }
    }

    /** The longest written value a question shows. */
    private static final int MAX_STATED = 512;

    /**
     * What a returned value holds, written the way an answer writes values, or null when it cannot
     * be written. Reads fields and the JDK's own containers, so no user code runs.
     */
    private static String stated(Object value) {
        StringBuilder out = new StringBuilder();
        return state(value, out, 0, false) && out.length() <= MAX_STATED ? out.toString() : null;
    }

    private static boolean state(Object v, StringBuilder out, int depth, boolean all) {
        int limit = all ? MAX_ENTRY : MAX_STATED;
        if (depth > 8 || out.length() > limit) return false;
        if (v == null) {
            out.append("null");
            return true;
        }
        Class<?> cls = v.getClass();
        if (cls == Boolean.class || cls == Byte.class || cls == Short.class || cls == Integer.class
                || cls == Long.class || v instanceof Double d && Double.isFinite(d)
                || v instanceof Float f && Float.isFinite(f)) {
            out.append(v);
            return true;
        }
        // NaN and the infinities are written as text, as they are for inputs.
        String name = cls.getName();
        if (cls == Double.class || cls == Float.class || cls == String.class || cls == Character.class
                || cls == BigDecimal.class || cls == BigInteger.class || StateHash.TIME_TYPES.contains(name)) {
            return quoted(v.toString(), out, limit);
        }
        if (v instanceof Enum<?> e) return quoted(e.name(), out, limit);
        // What only a change shows, so that a returned value is written as before.
        if (all && (v instanceof AtomicInteger || v instanceof AtomicLong || v instanceof AtomicBoolean)) {
            out.append(v);
            return true;
        }
        if (all && v instanceof AtomicReference<?> held) return part(held.get(), out, depth + 1, all);
        if (cls == Optional.class) return optional(((Optional<?>) v).orElse(null), out, depth, all);
        if (v instanceof OptionalInt o) return optional(o.isPresent() ? o.getAsInt() : null, out, depth, all);
        if (v instanceof OptionalLong o) return optional(o.isPresent() ? o.getAsLong() : null, out, depth, all);
        if (v instanceof OptionalDouble o) return optional(o.isPresent() ? o.getAsDouble() : null, out, depth, all);
        boolean list = StateHash.ORDERED_LISTS.contains(name);
        if (list || StateHash.ORDERED_SETS.contains(name) || StateHash.UNORDERED_SETS.contains(name)
                || name.equals("java.util.TreeSet") || name.equals("java.util.RegularEnumSet")
                || name.equals("java.util.JumboEnumSet") || all && name.equals("java.util.ArrayDeque")) {
            out.append(list || name.equals("java.util.ArrayDeque") ? "{\"list\":[" : "{\"set\":[");
            String between = "";
            for (Object item : (java.util.Collection<?>) v) {
                out.append(between);
                between = ",";
                if (!part(item, out, depth + 1, all)) return false;
            }
            out.append("]}");
            return true;
        }
        if (all && (StateHash.ORDERED_MAPS.contains(name) || StateHash.UNORDERED_MAPS.contains(name)
                || name.equals("java.util.TreeMap") || name.equals("java.util.EnumMap"))) {
            out.append("{\"map\":[");
            String between = "";
            for (Map.Entry<?, ?> entry : ((Map<?, ?>) v).entrySet()) {
                out.append(between).append('[');
                between = ",";
                if (!part(entry.getKey(), out, depth + 1, all)) return false;
                out.append(',');
                if (!part(entry.getValue(), out, depth + 1, all)) return false;
                out.append(']');
            }
            out.append("]}");
            return true;
        }
        if (all && cls.isArray()) {
            out.append("{\"list\":[");
            for (int i = 0; i < Array.getLength(v); i++) {
                if (i > 0) out.append(',');
                if (!part(Array.get(v, i), out, depth + 1, all)) return false;
            }
            out.append("]}");
            return true;
        }
        if (cls.isArray() || cls.getModule().isNamed() || cls.isHidden() || Proxy.isProxyClass(cls)
                || cls.isAnonymousClass() || cls.isLocalClass()) {
            return false;
        }
        out.append("{\"object\":");
        if (!quoted(name, out, limit)) return false;
        out.append(",\"fields\":{");
        Set<String> names = new java.util.HashSet<>();
        String between = "";
        for (Class<?> c = cls; c != null && c != Object.class && c != Record.class; c = c.getSuperclass()) {
            if (c.getModule().isNamed()) {
                if (all) break;
                return false;
            }
            for (Field field : c.getDeclaredFields()) {
                if (Modifier.isStatic(field.getModifiers())) continue;
                // A field of the compiler, or one that hides another of the same name.
                if (field.isSynthetic() || !names.add(field.getName())) {
                    if (all) continue;
                    return false;
                }
                Object held;
                try {
                    field.setAccessible(true);
                    held = field.get(v);
                } catch (RuntimeException | IllegalAccessException e) {
                    if (all) continue;
                    return false;
                }
                out.append(between);
                between = ",";
                if (!quoted(field.getName(), out, limit)) return false;
                out.append(':');
                if (!part(held, out, depth + 1, all)) return false;
            }
        }
        out.append("}}");
        return true;
    }

    private static boolean optional(Object held, StringBuilder out, int depth, boolean all) {
        out.append("{\"optional\":");
        if (!part(held, out, depth + 1, all)) return false;
        out.append('}');
        return true;
    }

    private static boolean quoted(String text, StringBuilder out, int limit) {
        out.append('"');
        for (int i = 0; i < text.length(); i++) {
            if (out.length() > limit) return false;
            char c = text.charAt(i);
            if (Character.isHighSurrogate(c) && i + 1 < text.length()
                    && Character.isLowSurrogate(text.charAt(i + 1))) {
                out.append(c).append(text.charAt(++i));
            } else if (Character.isSurrogate(c)) {
                return false;
            } else if (c == '"' || c == '\\') {
                out.append('\\').append(c);
            } else if (c < 0x20) {
                out.append("\\u00").append(HexFormat.of().toHexDigits((byte) c));
            } else {
                out.append(c);
            }
        }
        out.append('"');
        return true;
    }

    /** A value inside another. A change shows the rest when one part cannot be written. */
    private static boolean part(Object value, StringBuilder out, int depth, boolean all) {
        int mark = out.length();
        if (state(value, out, depth, all)) return true;
        if (!all || out.length() > MAX_ENTRY) return false;
        out.setLength(mark);
        out.append(UNREAD);
        return true;
    }

    /** The longest written field or argument, and all the changes one call shows. */
    private static final int MAX_ENTRY = 2000;
    private static final int MAX_CHANGES = 6000;
    private static final String UNREAD = "{\"unread\":true}";

    /**
     * The fields of the object a call goes to, and what the call was given, each written on its
     * own. An argument is named by its place in the input, after "@".
     */
    private static Map<String, String> snapshot(Object receiver, Object[] built, Object[] given) {
        Map<String, String> out = new java.util.LinkedHashMap<>();
        for (Class<?> c = receiver.getClass(); c != null && !c.getModule().isNamed(); c = c.getSuperclass()) {
            for (Field field : c.getDeclaredFields()) {
                if (Modifier.isStatic(field.getModifiers()) || field.isSynthetic()) continue;
                if (out.containsKey(field.getName())) continue;
                try {
                    field.setAccessible(true);
                    out.put(field.getName(), entry(field.get(receiver)));
                } catch (RuntimeException | IllegalAccessException e) {
                    out.put(field.getName(), UNREAD);
                }
            }
        }
        for (int k = 0; k < given.length; k++) out.put("@" + (built.length + k), entry(given[k]));
        return out;
    }

    private static String entry(Object value) {
        StringBuilder out = new StringBuilder();
        return state(value, out, 0, true) && out.length() <= MAX_ENTRY ? out.toString() : UNREAD;
    }

    /**
     * What differs in writing between two snapshots, as they were and are, and the names of the
     * entries that hold something not written. MNM finds the changed parts.
     */
    private static String altered(Map<String, String> before, Map<String, String> after,
            List<Integer> idle) {
        StringBuilder was = new StringBuilder();
        StringBuilder now = new StringBuilder();
        StringBuilder unread = new StringBuilder();
        for (Map.Entry<String, String> entry : after.entrySet()) {
            String old = before.getOrDefault(entry.getKey(), UNREAD);
            String held = entry.getValue();
            StringBuilder name = new StringBuilder();
            if (!quoted(entry.getKey(), name, MAX_ENTRY)) continue;
            boolean partly = old.contains(UNREAD) || held.contains(UNREAD);
            boolean changed = !old.equals(held);
            if (changed && was.length() + now.length() + old.length() + held.length() > MAX_CHANGES) {
                partly = true;
                changed = false;
            }
            if (partly) unread.append(unread.length() == 0 ? "" : ",").append(name);
            if (!changed) continue;
            String between = was.length() == 0 ? "" : ",";
            was.append(between).append(name).append(':').append(old);
            now.append(between).append(name).append(':').append(held);
        }
        return "{\"before\":{" + was + "},\"after\":{" + now + "},\"unread\":[" + unread
                + "],\"idle\":" + idle.toString().replace(" ", "") + "}";
    }

    /** Deterministic structural SHA-256 hasher that never invokes user code. */
    private static final class StateHash {
        private static final int MAX_DEPTH = 16;
        private static final int MAX_NODES = 1024;
        private static final int MAX_BUFFER_BYTES = 65536;
        private static final int MAX_TOTAL_BYTES = 262144;
        private static final int MAX_SEEN = 2048;
        private static final int MAX_SEQ_LEN = 65536;
        private static final Set<String> ORDERED_LISTS = Set.of(
                "java.util.ArrayList",
                "java.util.LinkedList",
                "java.util.Vector",
                "java.util.Stack",
                "java.util.Arrays$ArrayList",
                "java.util.concurrent.CopyOnWriteArrayList",
                "java.util.ImmutableCollections$List12",
                "java.util.ImmutableCollections$ListN",
                "java.util.ImmutableCollections$SubList",
                "java.util.Collections$EmptyList",
                "java.util.Collections$SingletonList",
                "java.util.Collections$CopiesList");
        private static final Set<String> ORDERED_SETS = Set.of(
                "java.util.LinkedHashSet",
                "java.util.concurrent.CopyOnWriteArraySet");
        private static final Set<String> UNORDERED_SETS = Set.of(
                "java.util.HashSet",
                "java.util.ImmutableCollections$Set12",
                "java.util.ImmutableCollections$SetN",
                "java.util.Collections$EmptySet",
                "java.util.Collections$SingletonSet");
        private static final Set<String> ORDERED_MAPS = Set.of("java.util.LinkedHashMap");
        private static final Set<String> UNORDERED_MAPS = Set.of(
                "java.util.HashMap",
                "java.util.concurrent.ConcurrentHashMap",
                "java.util.ImmutableCollections$Map1",
                "java.util.ImmutableCollections$MapN",
                "java.util.Collections$EmptyMap",
                "java.util.Collections$SingletonMap");
        private static final Set<String> TIME_TYPES = Set.of(
                "java.time.Instant",
                "java.time.LocalDate",
                "java.time.LocalTime",
                "java.time.LocalDateTime",
                "java.time.Duration",
                "java.time.Period",
                "java.time.ZoneOffset",
                "java.time.ZonedDateTime",
                "java.time.OffsetDateTime",
                "java.time.ZoneRegion",
                "java.time.YearMonth");
        private static final Set<String> BYTE_BUFFERS = Set.of(
                "java.nio.HeapByteBuffer",
                "java.nio.DirectByteBuffer",
                "java.nio.HeapByteBufferR",
                "java.nio.DirectByteBufferR");

        private final MessageDigest md;
        private final int fieldIndex;
        private final int[] localSeq;
        private final IdentityHashMap<Object, Long> seen;
        private final IdentityHashMap<Object, Boolean> unorderedObjects;
        private final int[] nodes;
        private final int[] bytes;
        private final IdentityHashMap<Object, Boolean> entryObjects;
        /** Where the field names of each class met are noted, when asked for. */
        private final Set<String> layouts;

        private StateHash(
                int fieldIndex,
                int[] localSeq,
                IdentityHashMap<Object, Long> seen,
                IdentityHashMap<Object, Boolean> unorderedObjects,
                int[] nodes,
                int[] bytes,
                IdentityHashMap<Object, Boolean> entryObjects,
                Set<String> layouts) {
            try {
                this.md = MessageDigest.getInstance("SHA-256");
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
            this.fieldIndex = fieldIndex;
            this.localSeq = localSeq;
            this.seen = seen;
            this.unorderedObjects = unorderedObjects;
            this.nodes = nodes;
            this.bytes = bytes;
            this.entryObjects = entryObjects;
            this.layouts = layouts;
        }

        private void tag(String t) {
            byte[] b = t.getBytes(StandardCharsets.UTF_8);
            putInt(b.length);
            md.update(b);
        }

        private void putInt(int v) {
            md.update((byte) (v >>> 24));
            md.update((byte) (v >>> 16));
            md.update((byte) (v >>> 8));
            md.update((byte) v);
        }

        private void putLong(long v) {
            putInt((int) (v >>> 32));
            putInt((int) v);
        }

        private boolean chargeBytes(int n) {
            bytes[0] += n;
            return bytes[0] <= MAX_TOTAL_BYTES;
        }

        private void putBytes(byte[] b) {
            putInt(b.length);
            md.update(b);
        }

        private boolean putCharSeq(CharSequence seq) {
            int len = seq.length();
            if (len > MAX_SEQ_LEN || !chargeBytes(len * 2)) return false;
            putInt(len);
            byte[] buf = new byte[Math.min(len * 2, 1024)];
            int pos = 0;
            for (int i = 0; i < len; i++) {
                char c = seq.charAt(i);
                buf[pos++] = (byte) (c >>> 8);
                buf[pos++] = (byte) c;
                if (pos == buf.length) {
                    md.update(buf, 0, pos);
                    pos = 0;
                }
            }
            if (pos > 0) md.update(buf, 0, pos);
            return true;
        }

        byte[] digest() {
            return md.digest();
        }

        private boolean hashUnordered(int size, Iterable<?> items, boolean isMap, int depth) {
            if (size > MAX_NODES || seen.size() > MAX_SEEN) return false;
            List<byte[]> digests = new ArrayList<>(size);
            IdentityHashMap<Object, Boolean> crossEntry = new IdentityHashMap<>();
            for (Object item : items) {
                IdentityHashMap<Object, Long> localSeen = new IdentityHashMap<>(seen);
                IdentityHashMap<Object, Boolean> localNew = new IdentityHashMap<>();
                StateHash sub = new StateHash(fieldIndex, localSeq, localSeen, unorderedObjects, nodes, bytes, localNew, layouts);
                if (isMap) {
                    Map.Entry<?, ?> entry = (Map.Entry<?, ?>) item;
                    if (!sub.value(entry.getKey(), depth + 1)
                            || !sub.value(entry.getValue(), depth + 1)) {
                        return false;
                    }
                } else if (!sub.value(item, depth + 1)) {
                    return false;
                }
                for (Object obj : localNew.keySet()) {
                    if (crossEntry.put(obj, Boolean.TRUE) != null) {
                        // Shared non-value object across unordered entries cannot be canonicalized.
                        return false;
                    }
                    if (entryObjects != null) {
                        entryObjects.put(obj, Boolean.TRUE);
                    }
                }
                digests.add(sub.digest());
            }
            unorderedObjects.putAll(crossEntry);
            digests.sort(Arrays::compareUnsigned);
            putInt(digests.size());
            for (byte[] d : digests) putBytes(d);
            return true;
        }

        private boolean safeComparator(Comparator<?> comp) {
            if (comp == null || comp == String.CASE_INSENSITIVE_ORDER) {
                tag(comp == null ? "" : comp.getClass().getName());
                return true;
            }
            return false;
        }

        boolean value(Object v, int depth) {
            if (depth > MAX_DEPTH || ++nodes[0] > MAX_NODES) return false;
            if (v == null) {
                tag("null");
                return true;
            }
            Class<?> cls = v.getClass();
            if (cls == Boolean.class) { tag("Z"); md.update((byte) ((Boolean) v ? 1 : 0)); return true; }
            if (cls == Byte.class) { tag("B"); md.update((Byte) v); return true; }
            if (cls == Short.class) { tag("S"); putInt((Short) v); return true; }
            if (cls == Character.class) { tag("C"); putInt((Character) v); return true; }
            if (cls == Integer.class) { tag("I"); putInt((Integer) v); return true; }
            if (cls == Long.class) { tag("J"); putLong((Long) v); return true; }
            if (cls == Float.class) { tag("F"); putInt(Float.floatToRawIntBits((Float) v)); return true; }
            if (cls == Double.class) { tag("D"); putLong(Double.doubleToRawLongBits((Double) v)); return true; }
            if (cls == String.class) { tag("str"); return putCharSeq((String) v); }
            if (v instanceof Enum<?> e) {
                tag("enum");
                tag(e.getDeclaringClass().getName());
                tag(e.name());
                return true;
            }
            if (cls == Class.class) { tag("cls"); tag(((Class<?>) v).getName()); return true; }
            if (cls == BigDecimal.class) {
                BigDecimal bd = (BigDecimal) v;
                BigInteger unscaled = bd.unscaledValue();
                if (unscaled.bitLength() > MAX_BUFFER_BYTES) return false;
                byte[] raw = unscaled.toByteArray();
                if (!chargeBytes(raw.length)) return false;
                tag("bd");
                putBytes(raw);
                putInt(bd.scale());
                return true;
            }
            if (cls == BigInteger.class) {
                BigInteger bi = (BigInteger) v;
                if (bi.bitLength() > MAX_BUFFER_BYTES) return false;
                byte[] raw = bi.toByteArray();
                if (!chargeBytes(raw.length)) return false;
                tag("bi");
                putBytes(raw);
                return true;
            }
            if (cls == Optional.class) {
                Optional<?> opt = (Optional<?>) v;
                tag("opt");
                if (opt.isPresent()) {
                    return value(opt.get(), depth + 1);
                }
                tag("empty");
                return true;
            }
            if (cls == OptionalInt.class) {
                OptionalInt opt = (OptionalInt) v;
                tag("optI");
                putInt(opt.isPresent() ? 1 : 0);
                if (opt.isPresent()) putInt(opt.getAsInt());
                return true;
            }
            if (cls == OptionalLong.class) {
                OptionalLong opt = (OptionalLong) v;
                tag("optJ");
                putInt(opt.isPresent() ? 1 : 0);
                if (opt.isPresent()) putLong(opt.getAsLong());
                return true;
            }
            if (cls == OptionalDouble.class) {
                OptionalDouble opt = (OptionalDouble) v;
                tag("optD");
                putInt(opt.isPresent() ? 1 : 0);
                if (opt.isPresent()) putLong(Double.doubleToRawLongBits(opt.getAsDouble()));
                return true;
            }
            if (cls == UUID.class) {
                UUID u = (UUID) v;
                tag("uuid");
                putLong(u.getMostSignificantBits());
                putLong(u.getLeastSignificantBits());
                return true;
            }
            String name = cls.getName();
            if (TIME_TYPES.contains(name)) {
                tag(name);
                return putCharSeq(v.toString());
            }

            Long prior = seen.get(v);
            if (prior != null) {
                tag("ref");
                putLong(prior);
                return true;
            }
            if (unorderedObjects.containsKey(v) || seen.size() >= MAX_SEEN) {
                return false;
            }
            long id = ((long) fieldIndex << 32) | (localSeq[0]++ & 0xffffffffL);
            seen.put(v, id);
            if (entryObjects != null) {
                entryObjects.put(v, Boolean.TRUE);
            }

            if (cls == StringBuilder.class || cls == StringBuffer.class) {
                tag(name);
                return putCharSeq((CharSequence) v);
            }
            if (cls.isArray()) {
                return hashArray(v, cls, depth);
            }
            if (BYTE_BUFFERS.contains(name)) {
                ByteBuffer bb = (ByteBuffer) v;
                if (bb.capacity() > MAX_BUFFER_BYTES || !chargeBytes(bb.capacity())) return false;
                tag(name);
                tag(bb.order().toString());
                putInt(bb.position());
                putInt(bb.limit());
                putInt(bb.capacity());
                try {
                    putInt(bb.duplicate().reset().position());
                } catch (InvalidMarkException e) {
                    putInt(-1);
                }
                Long backing = bb.hasArray() ? seen.get(bb.array()) : null;
                if (backing != null) {
                    tag("on");
                    putLong(backing);
                }
                ByteBuffer dup = bb.duplicate();
                dup.clear();
                byte[] bytes = new byte[dup.remaining()];
                dup.get(bytes);
                putBytes(bytes);
                return true;
            }
            if (ORDERED_LISTS.contains(name)) {
                List<?> list = (List<?>) v;
                if (list.size() > MAX_NODES) return false;
                tag(kind(cls));
                putInt(list.size());
                for (Object item : list) {
                    if (!value(item, depth + 1)) return false;
                }
                return true;
            }
            if (ORDERED_SETS.contains(name) || name.equals("java.util.TreeSet")
                    || name.equals("java.util.RegularEnumSet") || name.equals("java.util.JumboEnumSet")) {
                Set<?> set = (Set<?>) v;
                if (set.size() > MAX_NODES) return false;
                if ((name.equals("java.util.RegularEnumSet") || name.equals("java.util.JumboEnumSet"))
                        && set.isEmpty()) {
                    return false;
                }
                tag(name);
                if (name.equals("java.util.TreeSet") && !safeComparator(((SortedSet<?>) v).comparator())) {
                    return false;
                }
                putInt(set.size());
                for (Object item : set) {
                    if (!value(item, depth + 1)) return false;
                }
                return true;
            }
            if (UNORDERED_SETS.contains(name)) {
                Set<?> set = (Set<?>) v;
                tag(kind(cls));
                return hashUnordered(set.size(), set, false, depth);
            }
            if (ORDERED_MAPS.contains(name) || name.equals("java.util.TreeMap")
                    || name.equals("java.util.EnumMap")) {
                Map<?, ?> map = (Map<?, ?>) v;
                if (map.size() > MAX_NODES) return false;
                if (name.equals("java.util.EnumMap") && map.isEmpty()) {
                    return false;
                }
                tag(name);
                if (name.equals("java.util.TreeMap") && !safeComparator(((SortedMap<?, ?>) v).comparator())) {
                    return false;
                }
                putInt(map.size());
                for (Map.Entry<?, ?> entry : map.entrySet()) {
                    if (!value(entry.getKey(), depth + 1)
                            || !value(entry.getValue(), depth + 1)) {
                        return false;
                    }
                }
                return true;
            }
            if (UNORDERED_MAPS.contains(name)) {
                Map<?, ?> map = (Map<?, ?>) v;
                tag(kind(cls));
                return hashUnordered(map.size(), map.entrySet(), true, depth);
            }
            // A lambda's class name changes between runs, and without it two lambdas look alike.
            // So its field is not compared.
            if (cls.isHidden()) return false;
            if (!cls.getModule().isNamed() && !Proxy.isProxyClass(cls)) {
                tag("obj");
                tag(name);
                for (Class<?> c = cls; c != null && c != Object.class; c = c.getSuperclass()) {
                    if (c.getModule().isNamed() && c != Record.class) return false;
                    Field[] fields = c.getDeclaredFields();
                    Arrays.sort(fields, Comparator.comparing(Field::getName));
                    tag(c.getName());
                    if (layouts != null) noteLayout(c, fields);
                    for (Field f : fields) {
                        if (Modifier.isStatic(f.getModifiers())) continue;
                        tag(f.getName());
                        Object fieldVal;
                        try {
                            f.setAccessible(true);
                            fieldVal = f.get(v);
                        } catch (RuntimeException | IllegalAccessException e) {
                            return false;
                        }
                        if (!value(fieldVal, depth + 1)) return false;
                    }
                }
                return true;
            }
            return false;
        }

        private void noteLayout(Class<?> owner, Field[] fields) {
            String names = Arrays.stream(fields).filter(f -> !Modifier.isStatic(f.getModifiers()))
                    .map(f -> f.getType().getName() + " " + f.getName())
                    .collect(java.util.stream.Collectors.joining(","));
            layouts.add(shortHash(owner.getName()) + "." + shortHash(names));
        }

        private static String shortHash(String text) {
            try {
                MessageDigest hash = MessageDigest.getInstance("SHA-256");
                return HexFormat.of().formatHex(hash.digest(text.getBytes(StandardCharsets.UTF_8)), 0, 4);
            } catch (java.security.NoSuchAlgorithmException e) {
                throw new IllegalStateException(e);
            }
        }

        private boolean hashArray(Object v, Class<?> cls, int depth) {
            tag("arr");
            tag(cls.getComponentType().getName());
            if (v instanceof boolean[] a) {
                if (a.length > MAX_BUFFER_BYTES || !chargeBytes(a.length)) return false;
                putInt(a.length);
                byte[] buf = new byte[Math.min(a.length, 1024)];
                for (int i = 0; i < a.length; ) {
                    int n = Math.min(buf.length, a.length - i);
                    for (int k = 0; k < n; k++) buf[k] = (byte) (a[i + k] ? 1 : 0);
                    md.update(buf, 0, n);
                    i += n;
                }
            } else if (v instanceof byte[] a) {
                if (a.length > MAX_BUFFER_BYTES || !chargeBytes(a.length)) return false;
                putBytes(a);
            } else if (v instanceof short[] a) {
                if (a.length > MAX_BUFFER_BYTES / 2 || !chargeBytes(a.length * 2)) return false;
                putInt(a.length);
                byte[] buf = new byte[Math.min(a.length * 2, 1024)];
                for (int i = 0; i < a.length; ) {
                    int n = Math.min(buf.length / 2, a.length - i);
                    for (int k = 0; k < n; k++) {
                        short x = a[i + k];
                        buf[k * 2] = (byte) (x >>> 8);
                        buf[k * 2 + 1] = (byte) x;
                    }
                    md.update(buf, 0, n * 2);
                    i += n;
                }
            } else if (v instanceof char[] a) {
                if (a.length > MAX_BUFFER_BYTES / 2 || !chargeBytes(a.length * 2)) return false;
                putInt(a.length);
                byte[] buf = new byte[Math.min(a.length * 2, 1024)];
                for (int i = 0; i < a.length; ) {
                    int n = Math.min(buf.length / 2, a.length - i);
                    for (int k = 0; k < n; k++) {
                        char x = a[i + k];
                        buf[k * 2] = (byte) (x >>> 8);
                        buf[k * 2 + 1] = (byte) x;
                    }
                    md.update(buf, 0, n * 2);
                    i += n;
                }
            } else if (v instanceof int[] a) {
                if (a.length > MAX_BUFFER_BYTES / 4 || !chargeBytes(a.length * 4)) return false;
                putInt(a.length);
                for (int x : a) putInt(x);
            } else if (v instanceof long[] a) {
                if (a.length > MAX_BUFFER_BYTES / 8 || !chargeBytes(a.length * 8)) return false;
                putInt(a.length);
                for (long x : a) putLong(x);
            } else if (v instanceof float[] a) {
                if (a.length > MAX_BUFFER_BYTES / 4 || !chargeBytes(a.length * 4)) return false;
                putInt(a.length);
                for (float x : a) putInt(Float.floatToRawIntBits(x));
            } else if (v instanceof double[] a) {
                if (a.length > MAX_BUFFER_BYTES / 8 || !chargeBytes(a.length * 8)) return false;
                putInt(a.length);
                for (double x : a) putLong(Double.doubleToRawLongBits(x));
            } else {
                Object[] a = (Object[]) v;
                if (a.length > MAX_NODES) return false;
                putInt(a.length);
                for (Object item : a) {
                    if (!value(item, depth + 1)) return false;
                }
            }
            return true;
        }
    }

    /**
     * Targets run in this order: 0 for the first types, 1 for other primitives and boxes, 2 for
     * buffers, 3 for built objects.
     */
    private static int tier(Type[] params) {
        if (Arrays.stream(params).anyMatch(t -> !(t instanceof Class<?> c) || builder(c) != null)) return 3;
        if (Arrays.stream(params).anyMatch(t -> t instanceof Class<?> c && buffer(c))) return 2;
        boolean first = Arrays.stream(params).allMatch(t -> t == int.class || t == long.class
                || t == boolean.class || t == String.class || t instanceof Class<?> c && c.isEnum());
        return first ? 0 : 1;
    }

    /** An input object, which a call may change like a buffer. */
    private static boolean builtObject(Object input) {
        // A list or set that was passed in is one too: a call may change what it holds.
        return input != null && !(input instanceof Enum<?>)
                && (object(input.getClass()) || input.getClass() == ArrayList.class
                        || input.getClass() == java.util.LinkedHashSet.class);
    }

    /** The digest of each buffer and object among the inputs, by its position. */
    private static Map<Integer, String> argumentDigests(Object[] first, Object[] second) {
        Map<Integer, String> digests = new TreeMap<>();
        int position = 0;
        for (Object[] inputs : new Object[][] {first, second}) {
            for (Object input : inputs) {
                if (input instanceof byte[] || input instanceof ByteBuffer) {
                    StateHash hasher = new StateHash(0, new int[] {0}, new IdentityHashMap<>(),
                            new IdentityHashMap<>(), new int[] {0}, new int[] {0}, null, null);
                    if (!hasher.value(input, 0)) throw new IllegalStateException("argument");
                    digests.put(position, HexFormat.of().formatHex(hasher.digest(), 0, 16));
                } else if (builtObject(input)) {
                    digests.put(position, objectDigest(input));
                }
                position++;
            }
        }
        return digests;
    }

    /** A digest of the contents and one of the field layout, or "unread" when a field cannot be read. */
    private static String objectDigest(Object input) {
        try {
            Set<String> layouts = new java.util.TreeSet<>();
            StateHash hasher = new StateHash(0, new int[] {0}, new IdentityHashMap<>(),
                    new IdentityHashMap<>(), new int[] {0}, new int[] {0}, null, layouts);
            if (!hasher.value(input, 0)) return "unread";
            return HexFormat.of().formatHex(hasher.digest(), 0, 16) + "/" + StateHash.shortHash(String.join(",", layouts));
        } catch (RuntimeException | LinkageError e) {
            return "unread";
        }
    }

    /** The inputs the call changed, with what they hold now, and the objects that cannot be read. */
    private static String writes(Map<Integer, String> before, Object[] first, Object[] second) {
        StringBuilder out = new StringBuilder();
        for (var after : argumentDigests(first, second).entrySet()) {
            if (after.getValue().equals(before.get(after.getKey())) && !after.getValue().equals("unread")) continue;
            out.append(out.isEmpty() ? ":@" : ",").append(after.getKey()).append('=').append(after.getValue());
        }
        return out.toString();
    }

    private static boolean supportedConstructor(Constructor<?> c) {
        Type[] params = types(c);
        boolean visible = Modifier.isPublic(c.getModifiers()) || !c.isSynthetic()
                && !Modifier.isPrivate(c.getModifiers()) && publiclyAccessible(c.getDeclaringClass());
        return visible && params.length <= MAX_VALUES && !needsOuterObject(c)
                && Arrays.stream(params).allMatch(t -> supports(t) && safeDescriptor(t));
    }

    /** An inner class is built from an object of its outer class, which no source declares. */
    private static boolean needsOuterObject(Executable member) {
        return hidden(member) > 0 && builder(member.getParameterTypes()[0]) != null;
    }

    private static Constructor<?> simplestConstructor(Class<?> owner) {
        if (Modifier.isAbstract(owner.getModifiers()) || owner.isEnum() || !publiclyAccessible(owner)) {
            return null;
        }
        return Arrays.stream(owner.getDeclaredConstructors())
                .filter(Probe::supportedConstructor)
                // A public constructor comes first. Types added later only build a receiver when
                // nothing else can.
                .min(Comparator.<Constructor<?>>comparingInt(c -> Modifier.isPublic(c.getModifiers()) ? 0 : 1)
                        .thenComparingInt(c -> tier(types(c)))
                        .thenComparingInt(Constructor::getParameterCount)
                        .thenComparing(c -> descriptors(types(c))))
                .orElse(null);
    }

    private static String encodeText(String value) {
        return encodeText(value, 512);
    }

    private static String encodeText(String value, int longest) {
        if (value.length() > longest) throw new IllegalArgumentException();
        StringBuilder encoded = new StringBuilder();
        for (int k = 0; k < value.length(); k++) {
            encoded.append(HexFormat.of().toHexDigits(value.charAt(k)));
        }
        return encoded.toString();
    }

    private static void writeLine(PrintStream report, int[] written, String line) {
        written[0] += line.getBytes(StandardCharsets.UTF_8).length + 1;
        if (written[0] > 1_850_000) throw new IllegalStateException("report limit");
        report.println(line);
    }

    private static String access(int modifiers) {
        return Modifier.isPublic(modifiers) ? "public" : Modifier.isProtected(modifiers) ? "protected"
                : Modifier.isPrivate(modifiers) ? "private" : "package";
    }

    /** A parameter type as the source outline writes it: the last name, without type arguments. */
    private static String outlineName(Type type) {
        return switch (type) {
            case Class<?> c when c.isArray() -> outlineName(c.getComponentType()) + "[]";
            case Class<?> c -> c.getSimpleName();
            case ParameterizedType p -> outlineName(p.getRawType());
            case GenericArrayType a -> outlineName(a.getGenericComponentType()) + "[]";
            case TypeVariable<?> v -> v.getName();
            default -> "?";
        };
    }

    /** How many leading parameters the compiler adds to a constructor, so no source declares them. */
    private static int hidden(Executable member) {
        Class<?> owner = member.getDeclaringClass();
        if (!(member instanceof Constructor)) return 0;
        if (owner.isEnum()) return 2;
        return owner.isMemberClass() && !Modifier.isStatic(owner.getModifiers()) ? 1 : 0;
    }

    private static String outlineSignature(Executable member) {
        Type[] params;
        try {
            params = member.getGenericParameterTypes();
        } catch (RuntimeException e) {
            params = member.getParameterTypes();
        }
        // A generic signature already leaves the added parameters out.
        int added = params.length == member.getParameterCount() ? hidden(member) : 0;
        String name = member instanceof Constructor ? "<init>" : member.getName();
        return name + "(" + Arrays.stream(params).skip(added).map(Probe::outlineName)
                .collect(java.util.stream.Collectors.joining(",")) + ")";
    }

    /** What every constant holds. Calls share the constants, so one call can change the next. */
    private static String constants(Class<?> owner) {
        StringBuilder held = new StringBuilder();
        for (Object constant : owner.getEnumConstants()) {
            held.append(stateDigests(constant, instanceFields(constant.getClass()), new Object[0], new Object[0]))
                    .append(';');
        }
        return held.toString();
    }

    /** An enum whose constants can receive a call. Asking for them would run the project's code. */
    private static boolean hasConstants(Class<?> owner) {
        return owner.isEnum() && publiclyAccessible(owner) && safeDescriptor(owner)
                && Arrays.stream(owner.getDeclaredFields()).anyMatch(Field::isEnumConstant);
    }

    /** Why a member cannot be run, in a fixed order. Empty when it can. */
    private static List<String> reasons(Executable member) {
        Class<?> owner = member.getDeclaringClass();
        boolean method = member instanceof Method;
        boolean instance = method && !Modifier.isStatic(member.getModifiers());
        boolean needsObject = instance && !owner.isEnum() || !method;
        Class<?>[] params = member.getParameterTypes();
        Type[] given = types(member);
        List<String> out = new ArrayList<>();
        // What another class of the package can call is run. A private member is not.
        if (Modifier.isPrivate(member.getModifiers())) out.add("not_public");
        if (!publiclyAccessible(owner)) out.add("owner_not_public");
        if (needsObject && Modifier.isAbstract(owner.getModifiers()) && !owner.isEnum()) out.add("owner_abstract");
        // A constant with a body of its own is an unnamed subclass of the enum.
        if (needsObject && (owner.isEnum() || owner.getSuperclass() != null && owner.getSuperclass().isEnum())) {
            out.add("enum_receiver");
        }
        if (instance && !owner.isEnum()
                && Arrays.stream(owner.getDeclaredConstructors()).noneMatch(Probe::supportedConstructor)) {
            out.add("no_supported_constructor");
        }
        if (!method && params.length == hidden(member)) out.add("constructor_without_parameters");
        if (params.length > MAX_VALUES) out.add("too_many_parameters");
        java.util.stream.IntStream.range(0, params.length)
                .filter(i -> i == 0 && needsOuterObject(member) || !supports(given[i]))
                .mapToObj(i -> "parameter_type:" + params[i].getTypeName())
                .distinct().forEach(out::add);
        if (member instanceof Method declared) {
            Class<?> result = declared.getReturnType();
            if (!compared(result) && !(result == void.class && (instance || tier(given) >= 2))) {
                out.add("return_type:" + result.getTypeName());
            }
        }
        if (method && !instance && params.length == 0) out.add("static_without_parameters");
        if (!safeName(owner.getName()) || method && !safeName(member.getName())
                || !Arrays.stream(params).allMatch(Probe::safeDescriptor)) {
            out.add("unsafe_name");
        }
        return out;
    }

    /** One `why` line for each member of a class that cannot be run, and who sees the others. */
    private static void explain(PrintStream report, Class<?> owner) {
        List<Executable> members = new ArrayList<>(Arrays.asList(owner.getDeclaredConstructors()));
        members.addAll(Arrays.asList(owner.getDeclaredMethods()));
        members.sort(Comparator.comparing(Executable::toString));
        for (Executable member : members) {
            if (member.isSynthetic() || member instanceof Method m && (m.isBridge() || writtenByCompiler(m))) continue;
            List<String> reasons = reasons(member);
            String signature = outlineSignature(member);
            if (!safeName(owner.getName()) || signature.chars().anyMatch(c -> c <= 0x20)) continue;
            if (!Modifier.isPublic(member.getModifiers())) {
                report.println("access " + owner.getName() + " " + signature + " " + access(member.getModifiers()));
            }
            if (reasons.isEmpty()) continue;
            report.println("why " + owner.getName() + " " + signature + " " + access(member.getModifiers())
                    + " " + String.join(",", reasons));
        }
    }

    /** The classes in the files the outline lists, whose skipped members are explained. */
    private static Set<String> outlined(Path members) throws Exception {
        Set<String> names = new java.util.HashSet<>();
        for (String line : Files.readAllLines(members)) {
            String[] fields = line.split(" ");
            if (fields.length == 5 && fields[0].equals("member")) names.add(fields[2]);
            if (line.equals("*")) names.add(line);
        }
        return names;
    }

    private static void inventory(PrintStream report, Path root, Set<String> changed) throws Exception {
        try (var files = Files.walk(root)) {
            for (Path file : files.filter(p -> p.toString().endsWith(".class")).sorted().toList()) {
                String name = root.relativize(file).toString().replace('/', '.');
                name = name.substring(0, name.length() - 6);
                if (name.endsWith("package-info") || name.equals("module-info")) continue;
                Class<?> owner = Class.forName(name, false, Probe.class.getClassLoader());
                if (changed.contains("*") || changed.contains(name)) explain(report, owner);
                Constructor<?> simplest = simplestConstructor(owner);
                boolean constructibleClass = !Modifier.isAbstract(owner.getModifiers())
                        && !owner.isEnum() && publiclyAccessible(owner);
                if (constructibleClass && safeName(name)) {
                    Constructor<?>[] ctors = owner.getDeclaredConstructors();
                    Arrays.sort(ctors, Comparator.comparing(Constructor::toString));
                    for (Constructor<?> ctor : ctors) {
                        if (ctor.isSynthetic()) continue;
                        if (supportedConstructor(ctor) && ctor.getParameterCount() >= 1) {
                            String mark = "+".repeat(Math.max(tier(types(ctor)),
                                    Modifier.isPublic(ctor.getModifiers()) ? 0 : 1));
                            report.println("ctor" + mark + " " + name + " " + descriptors(types(ctor)));
                        } else if (ctor.getParameterCount() >= 1) {
                            report.println("skip " + ctor.toString().replace('\r', ' ').replace('\n', ' '));
                        }
                    }
                }
                Method[] methods = owner.getDeclaredMethods();
                Arrays.sort(methods, Comparator.comparing(Method::toString));
                for (Method method : methods) {
                    if (method.isSynthetic() || method.isBridge() || writtenByCompiler(method)) continue;
                    Type[] params = types(method);
                    Class<?> result = method.getReturnType();
                    boolean callable = !Modifier.isPrivate(method.getModifiers())
                            && params.length <= MAX_VALUES
                            && safeName(name) && safeName(method.getName())
                            && Arrays.stream(params).allMatch(t -> supports(t) && safeDescriptor(t));
                    // Each "+" marks a type added later. Such a target may be left out of a full run.
                    int added = Math.max(tier(params), held(result) ? 2 : BOXES.contains(result) ? 1 : 0);
                    // As did a method of more than four values.
                    if (params.length > 4) added = Math.max(added, 1);
                    // A method that is not public came later too.
                    if (!Modifier.isPublic(method.getModifiers())) added = Math.max(added, 1);
                    String mark = "+".repeat(added);
                    if (callable && Modifier.isStatic(method.getModifiers()) && params.length >= 1
                            && publiclyAccessible(owner)
                            && (compared(result) || result == void.class && tier(params) >= 2)) {
                        report.println("run" + mark + " " + name + " " + method.getName() + " " + descriptors(params));
                    } else if (callable && !Modifier.isStatic(method.getModifiers()) && hasConstants(owner)
                            && (compared(result) || result == void.class)) {
                        // "!" keeps null out of the constants that receive the call.
                        report.println("ctor_new" + mark + " " + name + " !" + descriptor(owner)
                                + " " + method.getName() + " " + descriptors(params));
                    } else if (callable && !Modifier.isStatic(method.getModifiers())
                            && simplest != null
                            && (compared(result) || result == void.class)) {
                        if (simplest.getParameterCount() == 0) {
                            report.println("new" + mark + " " + name + " " + method.getName() + " " + descriptors(params));
                        } else {
                            mark = "+".repeat(Math.max(added, tier(types(simplest))));
                            report.println("ctor_new" + mark + " " + name + " " + descriptors(types(simplest))
                                    + " " + method.getName() + " " + descriptors(params));
                        }
                    } else {
                        report.println("skip " + method.toString().replace('\r', ' ').replace('\n', ' '));
                    }
                }
            }
        }
    }

    private static Class<?>[] parseParams(String spec) throws Exception {
        String[] names = (spec.isEmpty() || spec.equals("-")) ? new String[0] : spec.split(",");
        Class<?>[] params = new Class<?>[names.length];
        for (int i = 0; i < names.length; i++) params[i] = parameter(names[i]);
        return params;
    }

    private static void emitFieldsHeader(PrintStream report, int[] written, List<FieldSlot> slots) {
        StringBuilder header = new StringBuilder("fields:");
        for (int k = 0; k < slots.size(); k++) {
            if (k > 0) header.append(',');
            header.append(slots.get(k).label());
        }
        writeLine(report, written, header.toString());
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
            if (args.length == 2) {
                inventory(report, Path.of(args[0]), outlined(Path.of(args[1])));
                return;
            }
            int[] written = new int[] {0};
            boolean batch = args.length == 8 && args[6].equals("@cases");
            if (batch) {
                Class<?> owner = Class.forName(args[0]);
                String mode = args[1];
                Class<?>[] ctorParams = parseParams(args[2]);
                String methodName = args[3];
                Class<?>[] methodParams = parseParams(args[4]);
                boolean reverse = args[5].equals("2");
                String[] rows = Files.readAllLines(Path.of(args[7])).toArray(String[]::new);
                boolean isCtor = mode.equals("ctor");
                boolean isCtorNew = mode.equals("ctor_new");
                boolean isNew = mode.equals("new");
                boolean withState = isCtor || isCtorNew || isNew;
                // Questions show what a returned value holds. A comparison never writes it out.
                boolean writtenOut = Files.exists(Path.of(args[7]).resolveSibling("render"));
                if (!mode.equals("run") && !withState) {
                    throw new IllegalArgumentException();
                }
                // For an enum the one "constructor" input is the constant that receives the call.
                boolean onConstant = isCtorNew && hasConstants(owner)
                        && ctorParams.length == 1 && ctorParams[0] == owner;
                if (withState && !onConstant && (Modifier.isAbstract(owner.getModifiers()) || owner.isEnum()
                        || !publiclyAccessible(owner))) {
                    throw new IllegalArgumentException();
                }
                Constructor<?> constructor = onConstant ? null : isCtor
                        ? owner.getDeclaredConstructor(methodParams)
                        : (withState ? owner.getDeclaredConstructor(ctorParams) : null);
                if (constructor != null && !supportedConstructor(constructor)) {
                    throw new IllegalArgumentException();
                }
                if (constructor != null) constructor.setAccessible(true);
                if ((isCtor || isCtorNew && !onConstant) && constructor.getParameterCount() == 0) {
                    throw new IllegalArgumentException();
                }
                Method method = isCtor ? null : owner.getDeclaredMethod(methodName, methodParams);
                if (method != null) {
                    if (Modifier.isPrivate(method.getModifiers())) throw new IllegalArgumentException();
                    method.setAccessible(true);
                }
                // The names that arrived say no type arguments, so the member is asked for them.
                Type[] ctorTypes = constructor == null || isCtor ? ctorParams : types(constructor);
                Type[] methodTypes = types(isCtor ? constructor : method);
                // For a constructor target these are the constructor's own.
                if (methodTypes.length > MAX_VALUES
                        || !Arrays.stream(methodTypes).allMatch(t -> supports(t) && safeDescriptor(t))) {
                    throw new IllegalArgumentException();
                }
                Class<?> type = isCtor ? owner : method.getReturnType();
                if (!isCtor) {
                    boolean isStatic = Modifier.isStatic(method.getModifiers());
                    if ((mode.equals("run") && !isStatic) || (!mode.equals("run") && isStatic)) {
                        throw new IllegalArgumentException();
                    }
                    if (!compared(type) && !(type == void.class && (withState || tier(methodTypes) >= 2))) {
                        throw new IllegalArgumentException();
                    }
                }
                List<FieldSlot> slots = withState ? instanceFields(owner) : List.of();
                if (withState) {
                    emitFieldsHeader(report, written, slots);
                }
                int totalParams = isCtor ? methodParams.length : ctorParams.length + methodParams.length;
                String untouched = onConstant ? constants(owner) : null;
                List<Field> statics = staticFields(owner);
                for (int j = 0; j < rows.length; j++) {
                    int i = reverse ? rows.length - 1 - j : j;
                    // A scenario puts its earlier calls in front, each ended by "|".
                    // A "+" first asks for what the call changes.
                    boolean scenario = withState && rows[i].startsWith("+");
                    String row = scenario ? rows[i].substring(1) : rows[i];
                    String[] segments = row.split("\\|", -1);
                    int calls = segments.length - 1;
                    String[] fields = segments[calls].split(",", -1);
                    if (totalParams == 0 ? !segments[calls].isEmpty() : fields.length != totalParams) {
                        throw new IllegalArgumentException();
                    }
                    Object[] ctorInput = new Object[isCtor ? 0 : ctorParams.length];
                    Object[] methodInput = new Object[methodParams.length];
                    try {
                        for (int k = 0; k < ctorInput.length; k++) {
                            ctorInput[k] = decode(ctorTypes[k], fields[k], List.of());
                        }
                        // After earlier calls, the call may take what they returned.
                        for (int k = 0; calls == 0 && k < methodInput.length; k++) {
                            methodInput[k] = decode(methodTypes[k], fields[ctorInput.length + k], List.of());
                        }
                    } catch (InvocationTargetException e) {
                        if (e.getCause() instanceof LinkageError && !(e.getCause() instanceof ExceptionInInitializerError)) {
                            throw e;
                        }
                        writeLine(report, written, i + ":input_throw:" + encodeText(e.getCause().getClass().getName())
                                + (withState ? ":" : ""));
                        continue;
                    }
                    if (isCtor) {
                        Object[] input = methodInput;
                        Map<Integer, String> before = argumentDigests(input, new Object[0]);
                        List<StaticValue> held = staticState(statics);
                        Object receiver = null;
                        String channel;
                        String value;
                        try {
                            receiver = constructor.newInstance(input);
                            channel = "new";
                            value = "";
                        } catch (InvocationTargetException e) {
                            if (e.getCause() instanceof LinkageError && !(e.getCause() instanceof ExceptionInInitializerError)) {
                                throw e;
                            }
                            channel = "throw";
                            value = e.getCause().getClass().getName();
                        }
                        String state = receiver != null ? stateDigests(receiver, slots, input, new Object[0]) : "";
                        writeLine(report, written, i + ":" + channel + ":" + encodeText(value) + ":" + state
                                + withStatic(writes(before, input, new Object[0]), staticWrites(statics, held)));
                        continue;
                    }
                    Map<Integer, String> before = argumentDigests(ctorInput, methodInput);
                    Object receiver = onConstant ? ctorInput[0] : null;
                    if (withState && !onConstant) {
                        try {
                            receiver = constructor.newInstance(ctorInput);
                        } catch (InvocationTargetException e) {
                            if (e.getCause() instanceof LinkageError && !(e.getCause() instanceof ExceptionInInitializerError)) {
                                throw e;
                            }
                            if (isCtorNew) {
                                writeLine(report, written, i + ":ctor_throw:" + encodeText(e.getCause().getClass().getName()) + ":");
                                continue;
                            }
                            throw e;
                        }
                    }
                    // The earlier calls that changed nothing in writing.
                    List<Integer> idle = new ArrayList<>();
                    if (calls > 0) {
                        try {
                            if (onConstant) throw new Unreached("an enum constant is shared by every call");
                            List<Object> results = earlierCalls(segments, calls, receiver, ctorInput, idle);
                            for (int k = 0; k < methodInput.length; k++) {
                                methodInput[k] = decode(methodTypes[k], fields[ctorInput.length + k], results);
                            }
                        } catch (Unreached | InvocationTargetException e) {
                            if (e.getCause() instanceof LinkageError) throw e;
                            String why = e instanceof Unreached ? e.getMessage() : "an argument could not be built";
                            writeLine(report, written, i + ":setup_failed:"
                                    + encodeText(why.substring(0, Math.min(why.length(), 500))) + ":");
                            continue;
                        }
                        // What the earlier calls wrote is not what this call wrote.
                        before = argumentDigests(ctorInput, methodInput);
                    }
                    String channel;
                    String value;
                    List<StaticValue> held = staticState(statics);
                    Map<String, String> was = scenario ? snapshot(receiver, ctorInput, methodInput) : null;
                    try {
                        Object result = method.invoke(receiver, methodInput);
                        channel = type == void.class ? "void" : result == null ? "null"
                                : held(type) ? "object" : type.isEnum() ? "enum" : type.getName();
                        value = result == null ? ""
                                : held(type) ? returned(result, type, own(known(receiver, ctorInput, methodInput),
                                        receiver, slots))
                                : result instanceof Enum<?> e ? type.getName() + "." + e.name() : result.toString();
                        // A digest of "?" means the value could not be read.
                        String holds = writtenOut && channel.equals("object") && !value.endsWith("?")
                                ? stated(result) : null;
                        if (holds != null) value = value + "\n" + holds;
                    } catch (InvocationTargetException e) {
                        if (e.getCause() instanceof LinkageError && !(e.getCause() instanceof ExceptionInInitializerError)) {
                            throw e;
                        }
                        channel = "throw";
                        value = e.getCause().getClass().getName();
                    }
                    String changes = writes(before, ctorInput, methodInput);
                    if (onConstant && !constants(owner).equals(untouched)) {
                        // Position 0 is the constant, which is otherwise never listed.
                        changes = changes.isEmpty() ? ":@0=shared" : ":@0=shared," + changes.substring(2);
                    }
                    changes = withStatic(changes, staticWrites(statics, held));
                    String line = i + ":" + channel + ":"
                            + encodeText(value, channel.equals("object") ? 512 + 1 + MAX_STATED : 512)
                            + (withState ? ":" + stateDigests(receiver, slots, ctorInput, methodInput) : "")
                            + changes;
                    if (scenario) {
                        String altered = altered(was, snapshot(receiver, ctorInput, methodInput), idle);
                        line += ":!" + encodeText(altered, 4 * MAX_CHANGES);
                    }
                    writeLine(report, written, line);
                }
                report.flush();
                return;
            }
            // Non-batch path (`mnm compare` / `mnm demo`) remains static-only.
            boolean reverse = args[3].equals("2");
            Class<?>[] params = parseParams(args[2]);
            Class<?> owner = Class.forName(args[0]);
            Method method = owner.getDeclaredMethod(args[1], params);
            if (Modifier.isPrivate(method.getModifiers())) throw new IllegalArgumentException();
            method.setAccessible(true);
            Class<?> type = method.getReturnType();
            if (!Modifier.isStatic(method.getModifiers()) || !returns(type)) {
                throw new IllegalArgumentException();
            }
            String[] rows = Arrays.copyOfRange(args, 4, args.length);
            for (int j = 0; j < rows.length; j++) {
                int i = reverse ? rows.length - 1 - j : j;
                String[] fields = rows[i].split(",", -1);
                if (params.length == 0 ? !rows[i].isEmpty() : fields.length != params.length) {
                    throw new IllegalArgumentException();
                }
                Object[] input = new Object[params.length];
                for (int k = 0; k < input.length; k++) input[k] = decode(params[k], fields[k], List.of());
                String channel;
                String value;
                try {
                    Object result = method.invoke(null, input);
                    channel = result == null ? "null" : type.isEnum() ? "enum" : type.getName();
                    value = result == null ? "" : result instanceof Enum<?> e ? type.getName() + "." + e.name() : result.toString();
                } catch (InvocationTargetException e) {
                    if (e.getCause() instanceof LinkageError && !(e.getCause() instanceof ExceptionInInitializerError)) {
                        throw e;
                    }
                    channel = "throw";
                    value = e.getCause().getClass().getName();
                }
                writeLine(report, written, rows[i] + ":" + channel + ":" + encodeText(value));
            }
            report.flush();
        } finally {
            if (fileOut != null) report.close();
        }
    }
}
