package quiz;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

public class Scoreboard {
    private final Map<String, Player> players = new LinkedHashMap<>();
    private final List<Result> results = new ArrayList<>();

    public void add(Player player) {
        players.put(player.id(), player);
    }

    public void record(Result result) {
        if (!players.containsKey(result.playerId())) {
            throw new IllegalArgumentException("Unknown player " + result.playerId());
        }
        results.add(result);
    }

    public int pointsOf(String playerId) {
        return results.stream().filter(result -> result.playerId().equals(playerId)).mapToInt(Result::points).sum();
    }
}
