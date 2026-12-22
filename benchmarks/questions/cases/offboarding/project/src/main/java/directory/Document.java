package directory;

import java.util.Set;

public record Document(String id, String ownerId, Set<String> editorIds, boolean trashed) {}
