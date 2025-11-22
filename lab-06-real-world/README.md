# Lab 6: Building Real-World Fuzzers

## Overview

**Duration**: 2-3 hours
**Difficulty**: Advanced
**Prerequisites**: Labs 1-5

## Goals

By the end of this lab, you will:
- ✅ Understand real-world fuzzer architectures
- ✅ Learn from production fuzzers like VirtFuzz
- ✅ Build a QEMU-based fuzzer with LibAFL
- ✅ Handle complex scenarios: multi-core, snapshots, custom devices
- ✅ Integrate with existing tools (AFL++, coverage tools)
- ✅ Optimize for performance

## Real-World Case Study: VirtFuzz

[VirtFuzz](https://github.com/seemoo-lab/VirtFuzz) is an excellent example of LibAFL in production. Let's learn from its architecture:

### VirtFuzz Overview

**What it does**: Fuzzes virtio devices in QEMU VMs
**Key features**:
- QEMU integration via LibAFL QEMU
- Custom virtio device fuzzing
- Snapshot-based fuzzing (fast resets)
- Coverage-guided (edges + hitcounts)
- Multi-core support

### VirtFuzz Type Architecture

Let's analyze the types VirtFuzz uses (from their codebase):

```rust
// From VirtFuzz source
type MyExecutor<'a, H, OT, S> = QemuExecutor<'a, H, OT, S>;

type MyState = StdState<
    BytesInput,
    CachedOnDiskCorpus<BytesInput>,
    RomuDuoJrRand,
    OnDiskCorpus<BytesInput>,
>;
```

**Key insights**:
1. Uses `QemuExecutor` (from LibAFL QEMU)
2. Uses on-disk corpus (large corpus support)
3. Standard state with caching for performance
4. BytesInput (raw bytes to virtio devices)

### Type Complexity in VirtFuzz

Here's a real signature from VirtFuzz:

```rust
fn run_client<'a>(
    state: Option<StdState<BytesInput, CachedOnDiskCorpus<BytesInput>, _, _>>,
    mgr: LlmpRestartingEventManager<'a, _, _, _>,
    core_id: CoreId,
) -> Result<(), Error> {
    // Complex type orchestration
}
```

**Notice**:
- Explicit lifetime `'a` for the event manager
- Partial type inference with `_` (let compiler fill in)
- Complex event manager type (multi-core with LLMP)

---

## Project 1: Building a QEMU-Based Fuzzer

Let's build a fuzzer inspired by VirtFuzz that fuzzes a simple program in QEMU.

### Architecture

```
┌─────────────────────────────────────────────┐
│         LibAFL QEMU Fuzzer                  │
│                                             │
│  ┌─────────────────────────────────┐       │
│  │   LibAFL Components             │       │
│  │  - Corpus (on-disk)             │       │
│  │  - Feedback (coverage)          │       │
│  │  - Mutators (havoc)             │       │
│  └──────────┬──────────────────────┘       │
│             │                               │
│             ▼                               │
│  ┌─────────────────────────────────┐       │
│  │   QemuExecutor                  │       │
│  │  - Runs target in QEMU          │       │
│  │  - Collects coverage            │       │
│  │  - Takes snapshots              │       │
│  └──────────┬──────────────────────┘       │
│             │                               │
│             ▼                               │
│  ┌─────────────────────────────────┐       │
│  │   QEMU Hooks                    │       │
│  │  - Instruction hooks            │       │
│  │  - Memory access hooks          │       │
│  │  - Edge coverage hooks          │       │
│  └──────────┬──────────────────────┘       │
│             │                               │
│             ▼                               │
│  ┌─────────────────────────────────┐       │
│  │   Target Binary in QEMU         │       │
│  │  (ARM/x86/RISC-V/etc.)          │       │
│  └─────────────────────────────────┘       │
└─────────────────────────────────────────────┘
```

### Setup

Add LibAFL QEMU to your `Cargo.toml`:

```toml
[dependencies]
libafl = "0.11"
libafl_bolts = "0.11"
libafl_qemu = "0.11"
libafl_targets = "0.11"
```

### Step 1: Understanding QemuExecutor Types

```rust
use libafl_qemu::{
    Qemu, QemuExecutor, QemuHooks,
    emu::Emulator,
};

// The QemuExecutor signature
pub struct QemuExecutor<'a, H, OT, S>
where
    H: FnMut(&BytesInput) -> ExitKind,
    OT: ObserversTuple<BytesInput, S>,
    S: State + HasExecutions,
    'a: 'static,
{
    // Internal fields...
}
```

**Key points**:
- Lifetime `'a` for hooks that borrow from the emulator
- Generic over harness `H`, observers `OT`, and state `S`
- Requires `S: HasExecutions` for tracking exec count

### Step 2: Basic QEMU Fuzzer

```rust
use libafl::{
    corpus::{InMemoryCorpus, OnDiskCorpus},
    events::SimpleEventManager,
    executors::ExitKind,
    feedbacks::{CrashFeedback, MaxMapFeedback},
    fuzzer::{Fuzzer, StdFuzzer},
    inputs::BytesInput,
    monitors::SimpleMonitor,
    mutators::scheduled::{havoc_mutations, StdScheduledMutator},
    observers::StdMapObserver,
    schedulers::QueueScheduler,
    stages::mutational::StdMutationalStage,
    state::StdState,
    Error,
};
use libafl_bolts::{current_nanos, rands::StdRand, tuples::tuple_list};
use libafl_qemu::{Qemu, QemuExecutor, QemuHooks, Emulator};

const MAP_SIZE: usize = 65536;
static mut EDGES_MAP: [u8; MAP_SIZE] = [0; MAP_SIZE];

fn main() -> Result<(), Error> {
    println!("🚀 LibAFL QEMU Fuzzer");

    // Step 1: Initialize QEMU
    let args: Vec<String> = vec![
        "qemu-system-x86_64".to_string(),
        "-kernel".to_string(),
        "./target_binary".to_string(),
        // Add more QEMU args as needed
    ];

    let env: Vec<(String, String)> = vec![];

    let emu = Emulator::new(&args, &env)?;

    // Step 2: Set up QEMU hooks for coverage
    let hooks = QemuHooks::new();

    // Add edge coverage hook (simplified example)
    hooks.add_edge_hook(|emu, src, dst| {
        let index = (src ^ dst) as usize % MAP_SIZE;
        unsafe {
            EDGES_MAP[index] = EDGES_MAP[index].saturating_add(1);
        }
    });

    // Step 3: Create observer
    let edges_observer = unsafe {
        StdMapObserver::new("edges", &mut EDGES_MAP)
    };

    // Step 4: Create feedback
    let mut feedback = MaxMapFeedback::new(&edges_observer);
    let mut objective = CrashFeedback::new();

    // Step 5: Create state
    let mut state = StdState::new(
        StdRand::with_seed(current_nanos()),
        InMemoryCorpus::new(),
        OnDiskCorpus::new("./crashes")?,
        &mut feedback,
        &mut objective,
    )?;

    // Step 6: Create monitor and event manager
    let monitor = SimpleMonitor::new(|s| println!("{}", s));
    let mut mgr = SimpleEventManager::new(monitor);

    // Step 7: Create scheduler
    let scheduler = QueueScheduler::new();

    // Step 8: Create fuzzer
    let mut fuzzer = StdFuzzer::new(scheduler, feedback, objective);

    // Step 9: Create QEMU executor
    let mut executor = QemuExecutor::new(
        emu,
        tuple_list!(edges_observer),
        &mut fuzzer,
        &mut state,
        &mut mgr,
    )?;

    // Step 10: Load initial inputs
    state.load_initial_inputs(
        &mut fuzzer,
        &mut executor,
        &mut mgr,
        &[BytesInput::new(b"SEED".to_vec())],
    )?;

    // Step 11: Create stages
    let mutator = StdScheduledMutator::new(havoc_mutations());
    let mut stages = tuple_list!(StdMutationalStage::new(mutator));

    // Step 12: Fuzz!
    println!("✅ Starting fuzzing loop...");
    fuzzer.fuzz_loop(&mut stages, &mut executor, &mut state, &mut mgr)?;

    Ok(())
}
```

### Type Analysis: QEMU Fuzzer

Let's trace the types:

```rust
// Executor type
let executor: QemuExecutor<
    '_,                                    // Lifetime
    Emulator,                              // H (emulator)
    (StdMapObserver<'_, u8, false>,),     // OT (observers tuple)
    StdState<BytesInput, ...>              // S (state)
> = ...;

// State type
let state: StdState<
    BytesInput,                            // Input type
    InMemoryCorpus<BytesInput>,           // Corpus type
    StdRand,                               // RNG type
    OnDiskCorpus<BytesInput>,             // Solutions type
> = ...;
```

**Key observation**: All types must agree on `BytesInput`!

---

## Project 2: Snapshot-Based Fuzzing (Fast Resets)

One of VirtFuzz's key features is **snapshot-based fuzzing** for fast resets:

### The Problem

Traditional fuzzing:
1. Run input
2. Reset entire VM/process
3. Repeat

**Slow!** Resetting takes time.

### The Solution: Snapshots

1. Boot to interesting point
2. Take snapshot
3. Run input
4. Restore snapshot (fast!)
5. Repeat

### Implementation

```rust
use libafl_qemu::{QemuSnapshotManager, SnapshotId};

fn setup_snapshot_fuzzing() -> Result<(), Error> {
    // Create snapshot manager
    let mut snapshot_mgr = QemuSnapshotManager::new();

    // Boot QEMU to the interesting point
    emu.run_until_breakpoint(0x1234)?;  // Run to main()

    // Take snapshot
    let snapshot: SnapshotId = snapshot_mgr.save(&emu)?;
    println!("📸 Snapshot taken at main()");

    // Now in fuzzing loop:
    loop {
        // 1. Restore snapshot (fast!)
        snapshot_mgr.restore(&mut emu, snapshot)?;

        // 2. Run input
        let exit = executor.run_target(&mut fuzzer, &mut state, &mut mgr, &input)?;

        // 3. Process result
        // ... feedback, corpus update, etc.
    }

    Ok(())
}
```

### Type Complexity: Snapshots

```rust
pub struct QemuSnapshotManager {
    // ...
}

impl QemuSnapshotManager {
    pub fn save<S>(&mut self, emu: &Emulator) -> Result<SnapshotId, Error>
    where
        S: State,
    {
        // Save CPU state, memory, device state
    }

    pub fn restore<S>(&mut self, emu: &mut Emulator, id: SnapshotId) -> Result<(), Error>
    where
        S: State,
    {
        // Restore CPU state, memory, device state
    }
}
```

**No complex type bounds!** Snapshots are independent of fuzzing types.

---

## Project 3: Multi-Core Fuzzing

Scale to multiple cores for faster fuzzing:

### Architecture

```
┌──────────────┐     ┌──────────────┐     ┌──────────────┐
│   Core 0     │     │   Core 1     │     │   Core 2     │
│              │     │              │     │              │
│  Fuzzer      │     │  Fuzzer      │     │  Fuzzer      │
│  Instance    │     │  Instance    │     │  Instance    │
└──────┬───────┘     └──────┬───────┘     └──────┬───────┘
       │                    │                    │
       └────────────────────┼────────────────────┘
                            │
                   ┌────────▼────────┐
                   │  LLMP Broker    │
                   │  (Coordinator)  │
                   │                 │
                   │ - Shares corpus │
                   │ - Syncs stats   │
                   └─────────────────┘
```

### Implementation

```rust
use libafl::events::{LlmpRestartingEventManager, LlmpEventManager};
use libafl::bolts::shmem::{ShMemProvider, StdShMemProvider};
use libafl::bolts::launcher::Launcher;

fn main() -> Result<(), Error> {
    // Create multi-core launcher
    let shmem_provider = StdShMemProvider::new()?;

    let mut run_client = |state: Option<_>, mgr: LlmpRestartingEventManager<_, _, _>, _core_id| {
        // Each core runs this function
        fuzz_one_core(state, mgr)
    };

    // Launch on all cores
    Launcher::builder()
        .shmem_provider(shmem_provider)
        .configuration("default".into())
        .run_client(&mut run_client)
        .cores(&(0..num_cpus::get()).collect::<Vec<_>>())  // Use all cores
        .broker_port(1337)
        .build()
        .launch()?;

    Ok(())
}

fn fuzz_one_core<'a>(
    state: Option<StdState<BytesInput, _, _, _>>,
    mut mgr: LlmpRestartingEventManager<'a, _, _, _>,
) -> Result<(), Error> {
    // Set up fuzzer for this core
    let state = state.unwrap_or_else(|| {
        StdState::new(
            StdRand::with_seed(current_nanos()),
            InMemoryCorpus::new(),
            OnDiskCorpus::new("./crashes").unwrap(),
            &mut feedback,
            &mut objective,
        ).unwrap()
    });

    // ... rest of fuzzer setup

    // Fuzz!
    fuzzer.fuzz_loop(&mut stages, &mut executor, &mut state, &mut mgr)?;

    Ok(())
}
```

### Type Analysis: Multi-Core

```rust
// Event manager for multi-core
let mgr: LlmpRestartingEventManager<
    '_,                                    // Lifetime
    LlmpEventManager<_, _, _, _>,         // Inner event manager
    StdState<BytesInput, ...>,            // State type
    ...
> = ...;
```

**Key insight**: `LlmpRestartingEventManager` wraps a regular event manager and adds:
- Process restart on crash
- State restoration
- Broker communication

---

## Project 4: Custom Device Fuzzing (VirtFuzz-Style)

VirtFuzz fuzzes virtio devices. Let's build a simplified version:

### The Challenge

Fuzzing a device requires:
1. Setting up device state
2. Sending inputs to the right device registers
3. Handling device responses
4. Detecting crashes/bugs

### Custom Input Type

```rust
use libafl::inputs::Input;
use serde::{Serialize, Deserialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VirtioInput {
    pub queue_setup: Vec<u64>,     // Queue configuration
    pub buffer_data: Vec<u8>,       // Buffer contents
    pub descriptor_flags: u16,      // Descriptor flags
}

impl Input for VirtioInput {
    fn generate_name(&self, _idx: usize) -> String {
        format!("virtio_input_{}", self.buffer_data.len())
    }
}

impl HasTargetBytes for VirtioInput {
    fn target_bytes(&self) -> OwnedSlice<u8> {
        // Convert to bytes for coverage tracking
        OwnedSlice::from(self.buffer_data.clone())
    }
}
```

### Type Impact

Now our types change:

```rust
// Before (with BytesInput)
type MyState = StdState<BytesInput, ...>;
type MyExecutor = QemuExecutor<'_, _, _, StdState<BytesInput, ...>>;

// After (with VirtioInput)
type MyState = StdState<VirtioInput, ...>;
type MyExecutor = QemuExecutor<'_, _, _, StdState<VirtioInput, ...>>;
```

**Everything must change** to use `VirtioInput` instead of `BytesInput`!

### Custom Mutator for Virtio

```rust
use libafl::mutators::{Mutator, MutationResult};

pub struct VirtioMutator;

impl<I, S> Mutator<I, S> for VirtioMutator
where
    I: Input + HasTargetBytes,
    S: State + HasRand,
{
    fn mutate(
        &mut self,
        state: &mut S,
        input: &mut I,
        _stage_idx: i32,
    ) -> Result<MutationResult, Error> {
        // Cast to VirtioInput
        let virtio_input = input.downcast_mut::<VirtioInput>()
            .ok_or_else(|| Error::unknown("Not a VirtioInput"))?;

        // Mutate device-specific fields
        let rng = state.rand_mut();
        match rng.below(3) {
            0 => {
                // Mutate queue setup
                if !virtio_input.queue_setup.is_empty() {
                    let idx = rng.below(virtio_input.queue_setup.len());
                    virtio_input.queue_setup[idx] = rng.next();
                }
            }
            1 => {
                // Mutate buffer data
                if !virtio_input.buffer_data.is_empty() {
                    let idx = rng.below(virtio_input.buffer_data.len());
                    virtio_input.buffer_data[idx] = rng.next() as u8;
                }
            }
            2 => {
                // Mutate descriptor flags
                virtio_input.descriptor_flags ^= 1 << rng.below(16);
            }
            _ => unreachable!(),
        }

        Ok(MutationResult::Mutated)
    }
}
```

---

## Project 5: Integration with AFL++

LibAFL can work alongside AFL++:

### Shared Corpus

```rust
use libafl::corpus::OnDiskCorpus;

// AFL++ corpus directory
let afl_corpus_dir = "./afl_corpus";

// LibAFL can read AFL++ corpus
let corpus = OnDiskCorpus::new(afl_corpus_dir)?;

// Now LibAFL will sync with AFL++
let mut state = StdState::new(
    rng,
    corpus,  // ← Shared with AFL++
    solutions,
    &mut feedback,
    &mut objective,
)?;
```

### Import AFL++ findings

```rust
use std::fs;

fn import_afl_crashes() -> Result<Vec<BytesInput>, Error> {
    let mut crashes = Vec::new();

    for entry in fs::read_dir("./afl_output/crashes")? {
        let path = entry?.path();
        if path.is_file() {
            let data = fs::read(&path)?;
            crashes.push(BytesInput::new(data));
        }
    }

    println!("📥 Imported {} crashes from AFL++", crashes.len());
    Ok(crashes)
}
```

---

## Performance Optimization

### Tip 1: Use On-Disk Corpus for Large Campaigns

```rust
// Instead of InMemoryCorpus
let corpus = InMemoryCorpus::new();

// Use CachedOnDiskCorpus
use libafl::corpus::CachedOnDiskCorpus;
let corpus = CachedOnDiskCorpus::new("./corpus", 1000)?;  // Cache 1000 entries
```

### Tip 2: Tune MAP_SIZE

```rust
// Larger map = more precision, but slower
const MAP_SIZE: usize = 65536;  // Standard

// For complex targets
const MAP_SIZE: usize = 262144;  // 256K

// For simple targets
const MAP_SIZE: usize = 16384;  // 16K
```

### Tip 3: Use Release Builds

```bash
cargo build --release
RUSTFLAGS="-C target-cpu=native" cargo build --release  # Even faster
```

### Tip 4: Profile Your Fuzzer

```bash
cargo install flamegraph
cargo flamegraph --bin my_fuzzer
```

---

## Real-World Type Challenges

### Challenge 1: Combining Multiple Feedbacks

```rust
use libafl::feedbacks::{CombinedFeedback, MaxMapFeedback, TimeFeedback};

let feedback = CombinedFeedback::new(
    MaxMapFeedback::new(&map_obs),
    TimeFeedback::new(&time_obs),
);

// Now State type includes CombinedFeedback!
type MyState = StdState<
    BytesInput,
    InMemoryCorpus<BytesInput>,
    RomuDuoJrRand,
    OnDiskCorpus<BytesInput>,
    CombinedFeedback<...>,  // ← Complex feedback type
    CrashFeedback,
>;
```

**Tip**: Use type aliases:

```rust
type MyFeedback = CombinedFeedback<
    MaxMapFeedback<BytesInput, StdState<...>, ...>,
    TimeFeedback<BytesInput, StdState<...>>,
>;

type MyState = StdState<BytesInput, ..., MyFeedback, ...>;
```

---

### Challenge 2: Lifetime Hell with Hooks

```rust
// This doesn't work!
let emu = Emulator::new(...)?;
let hooks = emu.hooks();  // Borrows emu

let executor = QemuExecutor::new(
    emu,     // ← Moved!
    hooks,   // ← Still borrows emu! ERROR!
    ...
)?;
```

**Solution**: Use unsafe or restructure:

```rust
// Safe version: hooks managed by executor
let mut executor = QemuExecutor::new(emu, ...)?;
executor.add_edge_hook(|emu, src, dst| {
    // Hook closure
});
```

---

## Complete Real-World Example: Minimal VirtFuzz Clone

```rust
// A simplified VirtFuzz-style fuzzer
// Fuzzes a QEMU target with edge coverage

use libafl::prelude::*;
use libafl_qemu::*;

const MAP_SIZE: usize = 65536;
static mut EDGES: [u8; MAP_SIZE] = [0; MAP_SIZE];

type MyInput = BytesInput;
type MyState = StdState<MyInput, CachedOnDiskCorpus<MyInput>, RomuDuoJrRand, OnDiskCorpus<MyInput>>;

fn main() -> Result<(), Error> {
    // 1. Set up QEMU
    let emu = Emulator::builder()
        .args(&["qemu-system-x86_64", "-kernel", "./target"])
        .build()?;

    // 2. Set up hooks
    emu.add_edge_hook(|_, src, dst| {
        unsafe { EDGES[((src ^ dst) as usize) % MAP_SIZE] += 1; }
    });

    // 3. Observers & Feedback
    let edges_obs = unsafe { StdMapObserver::new("edges", &mut EDGES) };
    let mut feedback = MaxMapFeedback::new(&edges_obs);
    let mut objective = CrashFeedback::new();

    // 4. State
    let mut state = MyState::new(
        StdRand::with_seed(current_nanos()),
        CachedOnDiskCorpus::new("./corpus", 4096)?,
        OnDiskCorpus::new("./crashes")?,
        &mut feedback,
        &mut objective,
    )?;

    // 5. Event Manager (multi-core)
    let mon = MultiMonitor::new(|s| println!("{}", s));
    let mut mgr = SimpleEventManager::new(mon);

    // 6. Scheduler & Fuzzer
    let scheduler = QueueScheduler::new();
    let mut fuzzer = StdFuzzer::new(scheduler, feedback, objective);

    // 7. Executor
    let mut executor = QemuExecutor::new(
        emu,
        tuple_list!(edges_obs),
        &mut fuzzer,
        &mut state,
        &mut mgr,
    )?;

    // 8. Seeds
    state.load_initial_inputs(&mut fuzzer, &mut executor, &mut mgr, &[
        BytesInput::new(b"GET / HTTP/1.1\r\n\r\n".to_vec()),
    ])?;

    // 9. Mutations
    let mutator = StdScheduledMutator::new(havoc_mutations());
    let mut stages = tuple_list!(StdMutationalStage::new(mutator));

    // 10. Fuzz!
    fuzzer.fuzz_loop(&mut stages, &mut executor, &mut state, &mut mgr)?;
    Ok(())
}
```

**This 60-line fuzzer includes**:
- QEMU integration
- Edge coverage
- On-disk corpus (scalable)
- Crash detection
- Havoc mutations

---

## Key Takeaways

1. **Real-world fuzzers are complex**: Multiple components, careful type orchestration

2. **Learn from existing fuzzers**: VirtFuzz, LibAFL examples, production fuzzers

3. **Use type aliases**: Simplify complex types with `type MyState = ...`

4. **Performance matters**: On-disk corpus, multi-core, snapshots

5. **Start simple, iterate**: Begin with basic executor, add features incrementally

6. **Test incrementally**: Add one feature at a time, ensure it compiles

7. **Lifetimes are tricky**: QEMU hooks and borrowing require careful design

---

## Further Reading

### Real-World Fuzzers Using LibAFL

1. **VirtFuzz**: https://github.com/seemoo-lab/VirtFuzz
   - Fuzzes virtio devices in QEMU
   - Snapshot-based fuzzing
   - Great example of QEMU integration

2. **LibAFL Book Examples**: https://aflplus.plus/libafl-book/
   - baby_fuzzer: Minimal example
   - libfuzzer_libpng: Fuzzing real library
   - qemu_launcher: QEMU multi-core setup

3. **Butterfly Fuzz**: https://docs.rs/butterfly-fuzz/
   - Network protocol fuzzing
   - Custom PacketInput type
   - Good example of custom executors

### Resources

- [LibAFL Documentation](https://docs.rs/libafl/)
- [LibAFL GitHub](https://github.com/AFLplusplus/LibAFL)
- [LibAFL Discord](https://discord.gg/MKY8BZWWjH)
- [VirtFuzz Paper](https://github.com/seemoo-lab/VirtFuzz#publication)

---

## What You've Accomplished

🎉 **Congratulations!** You've completed the LibAFL tutorial series!

You now know:
- ✅ How LibAFL's type system works
- ✅ How to build simple fuzzers
- ✅ How observers and feedback interact
- ✅ How to implement custom executors
- ✅ How to debug trait bound errors
- ✅ How to build production-ready fuzzers

**You're ready to build your own fuzzers!**

---

## Next Steps

1. **Build a fuzzer for your target**: Apply what you've learned
2. **Contribute to LibAFL**: Fix bugs, add features
3. **Share your work**: Blog posts, conference talks, papers
4. **Help others**: Answer questions on Discord/GitHub

**Happy Fuzzing! 🐛🔨**
