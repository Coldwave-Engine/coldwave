// Jolt's job system on the program's one pool of workers (`frost_platform::workers`): what
// `jolt.cpp` steps a space with when it asks for threads. Put in front of `jolt.cpp`'s own
// code, after `jolt_contacts.h`, whose slots its jobs set.
#pragma once

#include <Jolt/Core/FixedSizeFreeList.h>
#include <Jolt/Core/JobSystemWithBarrier.h>
#include <algorithm>
#include <chrono>
#include <cstdint>
#include <thread>

namespace {
using namespace JPH;

// How a job reaches the program's one pool of workers (`frost_platform::workers`, through
// `jolt.rs`): `hand(handed, run, job)` queues work that calls `run(job, slot)` on whichever
// thread takes it, `slot` being that thread's number in the pool (0: not the pool's), and
// keeps it in `handed`, which the Rust side waits on when the step is over.
using Run = void (*)(void *job, uint32_t slot);
using Hand = void (*)(void *handed, Run run, void *job);

// Jolt's job system on the program's pool, in place of a pool of Jolt's own: one set of
// workers in a program, shared with Box2D and a script's loops. Jolt makes its jobs and
// barriers as for its own pool (`JobSystemWithBarrier`), and each job it queues is handed
// to the pool. A barrier's waiter runs its queued jobs itself meanwhile and a job runs
// once, whoever takes it first (`Job::Execute`), so a step ends whether or not a worker
// is free; a worker that comes to a job already run only gives back its reference.
class Pooled final : public JobSystemWithBarrier {
  public:
    Pooled(Hand hand, void *handed, uint threads)
        : JobSystemWithBarrier(cMaxPhysicsBarriers), hand(hand), handed(handed), threads(threads), most(threads) {
        jobs.Init(cMaxPhysicsJobs, cMaxPhysicsJobs);
    }

    int GetMaxConcurrency() const override { return int(threads) + 1; }

    // How many of the pool's threads the next step spreads its jobs for, at most the space's.
    void spread(uint count) { threads = std::min(count, most); }

    JobHandle CreateJob(const char *name, ColorArg color, const JobFunction &function, uint32 dependencies) override {
        uint32 index;
        // A full table waits for a job to end, as Jolt's own pool does.
        while ((index = jobs.ConstructObject(name, color, this, function, dependencies)) == Jobs::cInvalidObjectIndex)
            std::this_thread::sleep_for(std::chrono::microseconds(100));
        Job *job = &jobs.Get(index);
        JobHandle made(job);
        if (dependencies == 0)
            QueueJob(job);
        return made;
    }

    void CreateJobs(const char *name, ColorArg color, const JobFunction &function, JobHandle *made, uint32 count,
                    uint32 dependencies) override {
        for (uint32 at = 0; at < count; ++at)
            made[at] = CreateJob(name, color, function, dependencies);
    }

  protected:
    void QueueJob(Job *job) override {
        // The pool's reference, given back when the work runs.
        job->AddRef();
        hand(handed, &run, job);
    }

    void QueueJobs(Job **queued, uint count) override {
        for (uint at = 0; at < count; ++at)
            QueueJob(queued[at]);
    }

    void FreeJob(Job *job) override { jobs.DestructObject(job); }

  private:
    using Jobs = FixedSizeFreeList<Job>;

    static void run(void *job, uint32_t slot) {
        contact_worker = slot;
        Job *taken = static_cast<Job *>(job);
        taken->Execute();
        taken->Release();
    }

    Jobs jobs;
    Hand hand;
    void *handed;
    uint threads;
    uint most;
};
}
