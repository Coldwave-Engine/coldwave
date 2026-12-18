extends CharacterBody2D
## Walks on move_left/move_right, jumps on jump, picks up coins.

@export var speed: float = 90.0
@export var jump_speed := 240.0
@export var lives: int = 3

var coins := 0

func _physics_process(delta: float) -> void:
	velocity.y += 600.0 * delta
	velocity.x = Input.get_axis("move_left", "move_right") * speed
	if is_on_floor() and Input.is_action_just_pressed("jump"):
		velocity.y = -jump_speed
	move_and_slide()

func collect() -> void:
	coins += 1
	get_node("../Score").text = "Coins: %d" % coins
