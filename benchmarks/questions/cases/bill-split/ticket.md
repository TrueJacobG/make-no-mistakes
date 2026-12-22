# Split the bill

Somebody always ends up doing the maths on a napkin.

- For a dinner, given by its id, work out what each person at it owes. An unknown id is reported as
  not found.
- Everyone pays the same whole number of cents. The cents left over go one each to the first people on
  the list, so that the shares always add up to the total.
- A person listed twice counts once, at the place where they first appear. Ids are compared exactly.
- A total of 0 means everyone owes 0. A negative total, or a dinner with nobody on it, is refused.
- The answer keeps the order of the list.
