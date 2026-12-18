// The turn a joint holds its two bodies to, which Jolt keeps hidden. Part of jolt.cpp (the
// only file that includes it, inside its unnamed namespace), kept apart to keep each file
// short.
#pragma once

// A hinge, a slider and a weld hold their two bodies to the turn between them when the
// joint was made (a hinge's angle 0, its limits and its spring are measured from it).
// Jolt keeps it beside the joint's frames, not in them and not in its state, and works it
// out one way from frames in the world, as vj_joint_create gives them, and another from
// frames in the bodies' own, as vj_joint_again does: the two differ in their last bits
// when the bodies were turned, and a joint made again then went on to other bits than the
// joint first made. Jolt has no call that reads or sets it; an explicit instantiation may
// name a private member, so `Reach` hands out a pointer to it. vj_joint_frames keeps the
// turn after the frames and vj_joint_again puts it back, so the joint made again is the
// joint first made.
//
// Two other ways were not taken, on purpose. An accessor added to Jolt's own headers would
// be plainer, but the vendored Jolt is kept byte for byte (jolt/VENDORED), so every move
// to a new release would carry a patch. Making every joint from frames in the bodies' own
// from the start (taking the settings back from the joint Jolt made, and making it again
// from them) would give both ways one turn with nothing hidden reached, but it changes the
// turn of joints as first made, so it moves the recorded checksum of every game with a
// turned hinge, slider or weld (fixtures/kestle among them): that is the maintainers'
// choice to make, and this way moves none. If Jolt renames the member, this stops compiling.
template <class Tag, typename Tag::Member Pointer> struct Reach {
    friend typename Tag::Member reached(Tag) { return Pointer; }
};
struct HingeTurn {
    using Member = Quat HingeConstraint::*;
    friend Member reached(HingeTurn);
};
struct SliderTurn {
    using Member = Quat SliderConstraint::*;
    friend Member reached(SliderTurn);
};
struct WeldTurn {
    using Member = Quat FixedConstraint::*;
    friend Member reached(WeldTurn);
};
template struct Reach<HingeTurn, &HingeConstraint::mInvInitialOrientation>;
template struct Reach<SliderTurn, &SliderConstraint::mInvInitialOrientation>;
template struct Reach<WeldTurn, &FixedConstraint::mInvInitialOrientation>;

// The turn a joint holds its bodies to (see `Reach`), or null for a kind that has none.
Quat *turn_of(TwoBodyConstraint *joint) {
    switch (joint->GetSubType()) {
    case EConstraintSubType::Hinge:
        return &(static_cast<HingeConstraint *>(joint)->*reached(HingeTurn{}));
    case EConstraintSubType::Slider:
        return &(static_cast<SliderConstraint *>(joint)->*reached(SliderTurn{}));
    case EConstraintSubType::Fixed:
        return &(static_cast<FixedConstraint *>(joint)->*reached(WeldTurn{}));
    default:
        return nullptr;
    }
}
