# The mechanics' work list

Mechanics pick their next bike from a paper list. Show the list in the system instead.

It holds the jobs that are waiting or in progress. Jobs that are waiting for parts, done or collected are left out.

Order:

1. Jobs already in progress.
2. Then overdue jobs: the promised date is before today.
3. Then express jobs.
4. Then all the others.

A job appears once, in the first group it fits. Inside a group the earlier promised date comes first, then the earlier drop-off date, then the lower job number. With no such jobs the list is empty.
