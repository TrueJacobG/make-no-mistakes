package notes;

import java.time.Instant;
import java.util.ArrayList;
import java.util.List;

public class CommentThread {
    private final List<Comment> comments = new ArrayList<>();

    public Comment post(User author, String text, Instant now) {
        var comment = new Comment("c" + (comments.size() + 1), author.id(), now, text);
        comments.add(comment);
        return comment;
    }

    public List<Comment> comments() {
        return List.copyOf(comments);
    }
}
