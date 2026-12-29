---
name: frost-event-flow
description: Use when sending or reading gameplay events, handling contacts, sensors or the order events reach scripts.
---

# event-flow

Use when sending or reading gameplay events, handling contacts, sensors or the order events reach scripts.

| In a script | Does |
| --- | --- |
| `send("event", entity?, value?)` | Queues a world event. A number is sent as a 32-bit float |
| `events("event")` | The queued events of that name, each `{ entity = ..., value = ... }`, and `other` for an event between two entities (see Physics) |
| `page.say("won", { score = 3 })` | Tells the web page the game runs in a name and a plain value: `frost.on("won", ...)` in its script hears it, once, when the step is certain. With `{ player = 1 }` as a third value that player's page alone hears it, else every one. At most 16 a step, 4 KB each; nothing without a page and in a replay. See `events("page")` |
| `events("contact_enter")`, `events("contact_exit")` | Two colliders began or stopped touching this step, one or both on a dynamic body: `{ entity, other }`. Named as `sensor_enter` and `sensor_exit` are; `contact` and `contact_end`, their names before, are read as these for one more release, with a warning (W0314) |
| `events("sensor_enter")`, `events("sensor_exit")` | Something came into or left a sensor: `entity` is the sensor, `other` the visitor. A static collider or a tilemap is no visitor unless the sensor's `senses` is `"all"` |

- **Order.** Events come sorted by kind, then by the two entities' slots, `entity` being
  the lower slot for a contact; a list from `physics.overlap` is in slot order. The same
  game gives the same events in the same order on every machine and in a browser.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `AtOnce` | `player` | whole number | 0 | Whose press, from 0 |
| `AtOnce` | `action` | text | `""` | The action whose press shows it (E0617 if the game has none such) |
| `AtOnce` | `sound` | text | `""` | The sound the script plays with it, of the project's `sounds` (E0617); empty: none |
| `AtOnce` | `volume` | number | 1 | That sound's volume at the press |
| `AtOnce` | `steps` | whole number | 3 | How many steps the script shows it, fewer than pass between two shots |
| `AtOnce` | `ready` | true or false | false | Your script writes it each step: whether a press would fire now |

