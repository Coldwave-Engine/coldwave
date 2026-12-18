using UnityEngine;

// Walks left and right on the Horizontal axis and jumps on Jump.
public class Hero : MonoBehaviour
{
    public float speed = 4f;
    public int lives = 3;
    [SerializeField] bool canJump = true;
    public Transform spawnPoint;
    const float Gravity = 9.81f;

    Rigidbody2D body;

    void Start() { body = GetComponent<Rigidbody2D>(); }

    void Update()
    {
        var v = body.linearVelocity;
        v.x = Input.GetAxis("Horizontal") * speed;
        if (canJump && Input.GetButtonDown("Jump")) v.y = 7f;
        body.linearVelocity = v;
    }
}
