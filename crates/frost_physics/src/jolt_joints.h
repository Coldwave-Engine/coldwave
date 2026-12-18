// A hinge's or a slider's motor as a script sets it, and a joint as the last step left it,
// read from Jolt's own state. Part of jolt.cpp (the only file that includes it,
// inside its `extern "C"`, after `Space`, `wake` and vj_joint_create), kept apart to keep
// each file short. Only Jolt's public calls are used.
#pragma once

// Sets a hinge's or a slider's motor from five numbers: 0 its speed, 1 its most torque or
// force, 2 its spring's swings a second, 3 the spring's damping and 4 where the spring
// pulls it to (radians or metres from how it was made; Jolt holds it inside the limits).
// With a spring it pulls to that place, and with a speed too it drives at that speed as it
// pulls (Jolt's position-and-velocity motor); with only `power` above 0 it drives at
// `speed`; otherwise it is off. The torque or force is at most `power` either way.
void vj_joint_drive(void *space, uint32_t number, const float *motor) {
    Space *s = static_cast<Space *>(space);
    if (number >= s->joints.size() || s->joints[number] == nullptr)
        return;
    TwoBodyConstraint *joint = s->joints[number];
    float speed = motor[0], power = motor[1], spring = motor[2];
    EMotorState state = spring > 0.0f   ? (speed != 0.0f ? EMotorState::PositionAndVelocity : EMotorState::Position)
                        : power > 0.0f ? EMotorState::Velocity
                                       : EMotorState::Off;
    SpringSettings pull(ESpringMode::FrequencyAndDamping, spring, motor[3]);
    if (joint->GetSubType() == EConstraintSubType::Hinge) {
        HingeConstraint *hinge = static_cast<HingeConstraint *>(joint);
        hinge->GetMotorSettings().mSpringSettings = pull;
        hinge->GetMotorSettings().SetTorqueLimit(power > 0.0f ? power : FLT_MAX);
        hinge->SetTargetAngularVelocity(speed);
        hinge->SetTargetAngle(motor[4]);
        hinge->SetMotorState(state);
    } else if (joint->GetSubType() == EConstraintSubType::Slider) {
        SliderConstraint *slider = static_cast<SliderConstraint *>(joint);
        slider->GetMotorSettings().mSpringSettings = pull;
        slider->GetMotorSettings().SetForceLimit(power > 0.0f ? power : FLT_MAX);
        slider->SetTargetVelocity(speed);
        slider->SetTargetPosition(motor[4]);
        slider->SetMotorState(state);
    }
    wake(s, joint->GetBody2());
}

// Writes joint `number` as the last step left it, from Jolt's own state, in metres,
// radians and impulses of the step's last collision step: 0 where a hinge is (its angle
// from how it was made, -pi to pi, as Jolt measures it) or how far a slider has slid; 1
// how fast that changes, a second; 2 the motor's impulse; 3 the limits' impulse (above 0
// at the least, below 0 at the most, 0 between); 4-6 the impulse holding `from` at the
// point, in the world (a hinge, a ball and a weld; 0 for the others). 0 when there is no
// such joint. Reads only: nothing of the joint or its bodies changes.
int vj_joint_state(void *space, uint32_t number, float *out) {
    Space *s = static_cast<Space *>(space);
    if (number >= s->joints.size() || s->joints[number] == nullptr)
        return 0;
    TwoBodyConstraint *joint = s->joints[number];
    const Body *one = joint->GetBody1(), *other = joint->GetBody2();
    float at = 0.0f, rate = 0.0f, motor = 0.0f, limits = 0.0f;
    Vec3 held = Vec3::sZero();
    switch (joint->GetSubType()) {
    case EConstraintSubType::Hinge: {
        const HingeConstraint *hinge = static_cast<const HingeConstraint *>(joint);
        Vec3 axis = one->GetRotation() * hinge->GetLocalSpaceHingeAxis1();
        at = hinge->GetCurrentAngle();
        rate = (other->GetAngularVelocity() - one->GetAngularVelocity()).Dot(axis);
        motor = hinge->GetTotalLambdaMotor();
        limits = hinge->GetTotalLambdaRotationLimits();
        held = hinge->GetTotalLambdaPosition();
        break;
    }
    case EConstraintSubType::Slider: {
        // As SliderConstraint::GetCurrentPosition: d = u . a, with u from the point on
        // `to` to the point on `from` and a the line turning with `to`; its rate is
        // du/dt . a + u . (w1 x a).
        // Its frames (public) hold the points in each body and the line in `to`'s.
        const SliderConstraint *slider = static_cast<const SliderConstraint *>(joint);
        Mat44 frame1 = slider->GetConstraintToBody1Matrix();
        Vec3 r1 = one->GetRotation() * frame1.GetTranslation();
        Vec3 r2 = other->GetRotation() * slider->GetConstraintToBody2Matrix().GetTranslation();
        Vec3 u = Vec3(other->GetCenterOfMassPosition() - one->GetCenterOfMassPosition()) + r2 - r1;
        Vec3 axis = one->GetRotation() * frame1.GetAxisX();
        Vec3 w1 = one->GetAngularVelocity(), w2 = other->GetAngularVelocity();
        Vec3 du = other->GetLinearVelocity() + w2.Cross(r2) - one->GetLinearVelocity() - w1.Cross(r1);
        at = slider->GetCurrentPosition();
        rate = du.Dot(axis) + u.Dot(w1.Cross(axis));
        motor = slider->GetTotalLambdaMotor();
        limits = slider->GetTotalLambdaPositionLimits();
        break;
    }
    case EConstraintSubType::Point:
        held = static_cast<const PointConstraint *>(joint)->GetTotalLambdaPosition();
        break;
    case EConstraintSubType::Fixed:
        held = static_cast<const FixedConstraint *>(joint)->GetTotalLambdaPosition();
        break;
    default:
        break;
    }
    const float numbers[7] = {at, rate, motor, limits, held.GetX(), held.GetY(), held.GetZ()};
    for (int i = 0; i < 7; ++i)
        out[i] = numbers[i];
    return 1;
}
