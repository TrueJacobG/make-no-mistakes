package leave;

import java.util.ArrayList;
import java.util.List;

public final class Employee {
    private final String name;
    private final List<Leave> booked = new ArrayList<>();
    private int daysLeft;

    public Employee(String name, int daysLeft) {
        this.name = name;
        this.daysLeft = daysLeft;
    }

    public String name() {
        return name;
    }

    public int daysLeft() {
        return daysLeft;
    }

    public List<Leave> booked() {
        return List.copyOf(booked);
    }

    public void book(Leave leave) {
        booked.add(leave);
    }

    public void takeDays(int days) {
        daysLeft -= days;
    }
}
