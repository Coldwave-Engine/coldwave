# Port status

Porting `godot-mini` (Godot) to Coldwave. Kept by `port_status.py`; a new session resumes at
`python3 -I port_status.py next`. The port is complete only when every row is verified or skipped.

Progress: 11 of 11 rows verified or skipped; 0 blocked.

What the inventory found:
- 2 scripts (28 lines)

Statuses: todo, converted, verified (with the check that proves it), blocked: GAP, skipped: REASON.

| id | kind | item | status | verified by | notes |
| --- | --- | --- | --- | --- | --- |
| PF1 | prefab | coin.tscn (3 nodes) | verified | frost test game.toml: replay 150 steps and shots start, coins, jump the same |  |
| SC1 | scene | main.tscn (11 nodes) (main scene) | verified | frost test game.toml: replay 150 steps and shots start, coins, jump the same |  |
| SR1 | script | coin.gd (9 lines) | verified | frost check clean; main.luau's coin part held by BH1 |  |
| BH1 | behaviour | what coin.gd does | verified | port_expect.py: touching a coin takes it: one coin each, two in all (110 steps) |  |
| SR2 | script | player.gd (19 lines) | verified | frost check clean; main.luau's player part held by BH2, PH1, IN1-3 |  |
| BH2 | behaviour | what player.gd does | verified | port_expect.py: the player walks at its speed and jumps only from the floor (43 steps) |  |
| IN1 | input | action move_left | verified | port_expect.py: move_left walks left at 100 a second (50 steps) |  |
| IN2 | input | action move_right | verified | port_expect.py: move_right walks right through both coins (110 steps) |  |
| IN3 | input | action jump | verified | port_expect.py: jump lifts the player off the floor (30 steps) |  |
| PH1 | physics | gravity, collision layers and masks (project.godot, the bodies) | verified | port_expect.py: gravity pulls the player onto the ground, which holds it (60 steps) |  |
| A1 | art | art/ (3 files) | verified | frost test game.toml: replay 150 steps and shots start, coins, jump the same |  |
