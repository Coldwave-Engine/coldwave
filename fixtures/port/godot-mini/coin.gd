extends Area2D
## A coin: the player touching it takes it.

@export var value: int = 1

func _on_body_entered(body: Node2D) -> void:
	if body.has_method("collect"):
		body.collect()
		queue_free()
