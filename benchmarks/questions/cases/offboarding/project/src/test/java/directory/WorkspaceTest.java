package directory;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.Set;
import org.junit.jupiter.api.Test;

class WorkspaceTest {
    @Test
    void listsDocumentsByOwner() {
        var workspace = new Workspace();
        workspace.put(new Document("d1", "u1", Set.of(), false));
        workspace.put(new Document("d2", "u2", Set.of("u1"), false));
        assertEquals(1, workspace.documentsOwnedBy("u1").size());
    }
}
