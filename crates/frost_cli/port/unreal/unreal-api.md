# Unreal C++ and Blueprints to Coldwave C#

Every Coldwave name below is in `frost reference csharp` or `frost reference CALL`; check
a call's exact arguments there. Units: Unreal centimetres, z up, left-handed; Coldwave
metres, y up, right-handed. A glTF export already converts; numbers in code do not:
divide lengths by 100 and swap axes (Unreal (x, y, z) is Coldwave (y, z, -x) for a
forward x).

| Unreal | Coldwave C# |
| --- | --- |
| `UPROPERTY(EditAnywhere) float Speed` | a component in `[components]`: `World.Get(t, "Hero", "Speed")` |
| `BeginPlay` | `OnScene(string scene, ref State s)` |
| `Tick(DeltaTime)` | `Step(float dt, ...)`, fixed 1/60 |
| `GetActorLocation` / `SetActorLocation` | `World.Placed(t)` / `World.Place(t, x, y, z, qx, qy, qz, qw)` |
| `SetActorRotation(FRotator)` | `Quat.Turn(yaw, pitch, roll)` then `World.Place` |
| `AddMovementInput`, `UCharacterMovementComponent` | a `Mover`: `World.Set(t, "Mover", "vx", v)` (and `vz`); `Mover.grounded` |
| `Jump()` | set `Mover.vy` while grounded; gravity is the script's |
| `GetWorld()->SpawnActor<T>` | `World.Spawn("Transform", "Mesh", ..., name: "x")` then `World.Set` |
| `Destroy()` | `World.Despawn(t)` |
| `UGameplayStatics::GetPlayerPawn` | `World.Find("hero")` |
| `OnComponentBeginOverlap` | `Events.Count("sensor_enter")`, `Events.At(...)` on a sensor `Collider` |
| `OnComponentHit` | `"contact_enter"` events |
| `LineTraceSingleByChannel` | `Physics.Ray(x1, y1, z1, x2, y2, z2, mask)` |
| `AddImpulse` / `AddForce` | `Physics.Impulse` / `Physics.Force` |
| collision channels and presets | `Collider.layer` and `mask` bits |
| Input actions (`BindAction`, `BindAxis`) | `Input.Held("jump")`, `Input.Get("moveright")` |
| Event dispatchers, interfaces | `World.Send("hit", t, value)` and `Events.Count("hit")` |
| Timers (`SetTimer`) | a countdown in `[State]` |
| Timelines | `World.Tween(t, "Transform", "y", to, seconds)` |
| `UGameplayStatics::PlaySound2D` | `Sound.Play("sounds/hit.wav")`; music: `Music.Play` |
| `OpenLevel` | `Scene.Load("level2.toml")` |
| `USaveGame` | `Save.Get("slot")`, `Save.Set("slot", table)` |
| Data Tables, Data Assets | a TOML file in `data`: `Data.Get("data/items.toml")` |
| `FMath::RandRange` | `World.Random(a, b)` |
| `FMath::Sin`, `Atan2` | `Maths.Sin`, `Maths.Atan2` |
| Animation Blueprints, montages | `World.Set(t, "Pose", "clip", "run")` and a script choosing clips |
| Niagara, Cascade | `World.Emit(t, count)` (`frost reference animation`) |
| UMG widgets | UI nodes (`frost reference ui`) |
| `UE_LOG` | `World.Print` |

No counterpart today (rows `blocked:` with the gap after a `frost reference --search`):
Lumen and baked GI, Nanite, material graphs (Coldwave reads glTF PBR materials),
landscape layers beyond `Ground`, Chaos destruction, Control Rig, multiplayer
replication (Coldwave's network play is rollback in Luau), Behavior Trees (write the
logic as a script).
