package leave;

public final class LeaveDesk {
    private final Holidays holidays;

    public LeaveDesk(Holidays holidays) {
        this.holidays = holidays;
    }

    /** Returns whether the request was accepted. */
    public boolean request(Employee employee, Leave leave) {
        employee.book(leave);
        return true;
    }
}
