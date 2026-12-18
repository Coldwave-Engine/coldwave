// Contact callbacks run inside Jolt jobs. Each worker appends to its own list, so
// finding contacts does not serialize all workers on one mutex. A thread's slot is its
// number in the program's pool (`frost_platform::workers::number`), set as it takes a job
// (`Pooled` in jolt.cpp): 0 for the stepping thread, which no pool made. Two more cases
// share one list, under a lock: the pool is the program's, so other work may have grown
// it past 16; and a thread no pool made that is not this space's stepping thread may run
// one of its jobs (a thread waiting for its own work runs what is queued meanwhile:
// another space's stepping thread, in a program that steps two at once).
// Every space owns its lists. They are read/cleared only outside Update's job barrier.
// Rust sorts and deduplicates all pairs, so the order workers finish is unobservable.
#pragma once

#include <Jolt/Physics/Collision/ContactListener.h>
#include <array>
#include <cstdint>
#include <cstring>
#include <mutex>
#include <thread>
#include <vector>

namespace {
thread_local unsigned contact_worker = 0;

class Seen final : public JPH::ContactListener {
    // Keep different workers' vector metadata off the same cache line.
    struct alignas(64) List { std::vector<uint32_t> pairs; };
    std::array<List, 18> lists;
    std::mutex shared;
    // The thread that steps this space, set as each step starts (`clear`).
    std::thread::id stepping;

    void note(const JPH::Body &a, const JPH::Body &b) {
        bool own = contact_worker != 0 || std::this_thread::get_id() == stepping;
        if (own && contact_worker < lists.size() - 1) {
            auto &pairs = lists[contact_worker].pairs;
            pairs.push_back(a.GetID().GetIndex());
            pairs.push_back(b.GetID().GetIndex());
            return;
        }
        std::lock_guard<std::mutex> one_at_a_time(shared);
        auto &pairs = lists.back().pairs;
        pairs.push_back(a.GetID().GetIndex());
        pairs.push_back(b.GetID().GetIndex());
    }

  public:
    void OnContactAdded(const JPH::Body &a, const JPH::Body &b, const JPH::ContactManifold &, JPH::ContactSettings &) override { note(a, b); }
    void OnContactPersisted(const JPH::Body &a, const JPH::Body &b, const JPH::ContactManifold &, JPH::ContactSettings &) override { note(a, b); }

    void clear() {
        stepping = std::this_thread::get_id();
        for (auto &list : lists)
            list.pairs.clear();
    }

    int copy(uint32_t *out, int capacity) const {
        size_t count = 0;
        for (const auto &list : lists)
            count += list.pairs.size();
        if (size_t(capacity) >= count && count != 0) {
            for (const auto &list : lists) {
                if (!list.pairs.empty()) {
                    memcpy(out, list.pairs.data(), list.pairs.size() * sizeof(uint32_t));
                    out += list.pairs.size();
                }
            }
        }
        return int(count);
    }
};
}
