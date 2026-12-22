package directory;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

public class Workspace {
    private final Map<String, Account> accounts = new LinkedHashMap<>();
    private final Map<String, Document> documents = new LinkedHashMap<>();

    public void put(Account account) {
        accounts.put(account.id(), account);
    }

    public void put(Document document) {
        documents.put(document.id(), document);
    }

    public Account account(String id) {
        return accounts.get(id);
    }

    public Document document(String id) {
        return documents.get(id);
    }

    public List<Document> documentsOwnedBy(String accountId) {
        return documents.values().stream().filter(document -> document.ownerId().equals(accountId)).toList();
    }
}
