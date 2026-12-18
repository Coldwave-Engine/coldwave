# Port status

Porting `defold-mini` (Defold) to Coldwave. Kept by `port_status.py`; a new session resumes at
`python3 -I port_status.py next`. The port is complete only when every row is verified or skipped.

Progress: 11 of 11 rows verified or skipped; 0 blocked.

What the inventory found:
- 1 scripts (30 lines)

Statuses: todo, converted, verified (with the check that proves it), blocked: GAP, skipped: REASON.

| id | kind | item | status | verified by | notes |
| --- | --- | --- | --- | --- | --- |
| SC1 | scene | main/coins.collection (2 objects) | verified | frost test game.toml: replay 120 steps and shots start, coin the same |  |
| PF1 | prefab | main/hero.go | verified | frost test game.toml: replay 120 steps and shots start, coin the same |  |
| SC2 | scene | main/main.collection (4 objects) | verified | frost test game.toml: replay 120 steps and shots start, coin the same |  |
| SR1 | script | main/hero.script (30 lines) | verified | frost check clean; main.luau held by BH1, IN2, IN3, PH1 |  |
| BH1 | behaviour | what hero.script does | verified | port_expect.py: the hero walks at its speed; right wins over left; the touched coin is taken, the coin with no collision object is not (120 steps) |  |
| IN1 | input | action jump (input/game.input_binding) | skipped: bound as in the original (Space), but no script of the original reads jump |  |  |
| IN2 | input | action left (input/game.input_binding) | verified | port_expect.py: left walks left at 100 a second (40 steps) |  |
| IN3 | input | action right (input/game.input_binding) | verified | port_expect.py: right wins when both are held (30 steps) |  |
| IN4 | input | action touch (input/game.input_binding) | skipped: bound as in the original (mouse button 1), but no script of the original reads touch |  |  |
| PH1 | physics | gravity (game.project), collision groups and masks | verified | port_expect.py: no gravity moves the kinematic hero; it stays at its height (60 steps) |  |
| A1 | art | main/images/ (3 files) | verified | frost test game.toml: replay 120 steps and shots start, coin the same |  |
