package docs;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Optional;

public final class Document {
    private final User owner;
    private final Map<User, Role> members = new LinkedHashMap<>();

    public Document(User owner) {
        this.owner = owner;
    }

    public User owner() {
        return owner;
    }

    /** The role given to someone by sharing. The owner has none. */
    public Optional<Role> roleOf(User user) {
        return Optional.ofNullable(members.get(user));
    }

    public boolean canView(User user) {
        return user.equals(owner) || members.containsKey(user);
    }

    public boolean canEdit(User user) {
        return user.equals(owner) || members.get(user) == Role.EDITOR;
    }

    public void share(User by, User with, Role role) {
        if (!by.equals(owner)) {
            throw new SecurityException("Only the owner can share this document");
        }
        members.put(with, role);
    }
}
