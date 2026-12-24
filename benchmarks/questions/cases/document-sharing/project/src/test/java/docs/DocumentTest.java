package docs;

import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class DocumentTest {
    private final User olga = new User("olga@acme.example", "acme");
    private final User vic = new User("vic@acme.example", "acme");

    @Test
    void ownerCanShare() {
        Document document = new Document(olga);

        document.share(olga, vic, Role.EDITOR);

        assertTrue(document.canEdit(vic));
    }

    @Test
    void viewerCannotShare() {
        Document document = new Document(olga);
        document.share(olga, vic, Role.VIEWER);

        assertThrows(SecurityException.class,
                () -> document.share(vic, new User("uma@acme.example", "acme"), Role.VIEWER));
    }
}
