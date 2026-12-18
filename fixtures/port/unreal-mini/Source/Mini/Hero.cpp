// A hero that moves right and left and jumps. Hand-written for the port skills' tests.
#include "Hero.h"

AHero::AHero() { PrimaryActorTick.bCanEverTick = true; }

void AHero::BeginPlay() { Super::BeginPlay(); Lives = 3; }

void AHero::Tick(float DeltaTime)
{
    Super::Tick(DeltaTime);
    AddMovementInput(FVector(0, 1, 0), MoveRight * Speed * DeltaTime);
}
