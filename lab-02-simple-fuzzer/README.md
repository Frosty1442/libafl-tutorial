# Lab 2: Your First Simple Fuzzer

## Overview

**Duration**: 45-60 minutes
**Difficulty**: Beginner
**Prerequisites**: Lab 1 (understanding the type system)

## Goals

By the end of this lab, you will:
- ✅ Build a complete, working fuzzer
- ✅ Understand the basic fuzzer structure
- ✅ Successfully compile and run a fuzzing campaign
- ✅ See how the types from Lab 1 fit together in practice

## What We're Building

A simple fuzzer that tests a vulnerable C-style string parser. The target has a buffer overflow bug — your fuzzer will find it!

**Target function**:
```rust
fn parse_input(data: &[u8]) -> Result<(), ()> {
    // Bug: buffer overflow if data starts with "FUZZ" and is long enough
    if data.len() > 4 && &data[0..4] == b"FUZZ" {
        if data.len() > 100 {
            // This would crash in real code
            panic!("Buffer overflow!");
        }
    }
    Ok(())
}
```

## The Strategy: Start Simple

We'll build this fuzzer using **only the simple types** from LibAFL's standard library:

- `BytesInput` - simplest input type
- `StdState` - standard state implementation
- `SimpleMonitor` - basic statistics display
- `SimpleEventManager` - single-core event manager
- `StdFuzzer` - standard fuzzer implementation
- `InProcessExecutor` - fast in-process execution

This means **minimal type complexity** while you learn the structure.

## Step 1: Create the Project

```bash
cd lab-02-simple-fuzzer
cargo init simple-fuzzer
cd simple-fuzzer
```

## Step 2: Add Dependencies

Edit `Cargo.toml`:

```toml
[package]
name = "simple-fuzzer"
version = "0.1.0"
edition = "2021"

[dependencies]
libafl = "0.11"
libafl_bolts = "0.11"

[[bin]]
name = "fuzzer"
path = "src/main.rs"
```

## Step 3: Understand the Structure

Every LibAFL fuzzer follows this pattern:

```
1. Define the harness (function that runs target with input)
2. Create observers (watch what happens during execution)
3. Create feedback (decide if input is interesting)
4. Create state (fuzzer's memory)
5. Create scheduler (picks inputs from corpus)
6. Create fuzzer (orchestrates everything)
7. Create executor (runs the harness)
8. Create stages (mutations, etc.)
9. Run the fuzzing loop
```

Let's build each piece!

## Step 4: The Complete Code

Create `src/main.rs`:

```rust
use libafl::{
    corpus::{InMemoryCorpus, OnDiskCorpus},
    events::SimpleEventManager,
    executors::{inprocess::InProcessExecutor, ExitKind},
    feedbacks::{CrashFeedback, MaxMapFeedback},
    fuzzer::{Fuzzer, StdFuzzer},
    inputs::{BytesInput, HasTargetBytes},
    monitors::SimpleMonitor,
    mutators::{havoc_mutations::havoc_mutations, scheduled::HavocScheduledMutator},
    observers::StdMapObserver,
    schedulers::QueueScheduler,
    stages::mutational::StdMutationalStage,
    state::StdState,
    Evaluator,  // Needed for add_input method
    Error,
};
use libafl_bolts::{
    current_nanos, rands::StdRand, tuples::tuple_list, AsSlice,
};

/// The target function we're fuzzing
/// This has a deliberate bug!
fn parse_input(data: &[u8]) -> Result<(), ()> {
    if data.len() > 4 && &data[0..4] == b"FUZZ" {
        if data.len() > 100 {
            // Simulate a crash (buffer overflow)
            panic!("Buffer overflow detected!");
        }
    }
    Ok(())
}

/// Coverage map - tracks which code paths we've hit
/// In a real fuzzer, this would use actual coverage instrumentation
static mut COVERAGE_MAP: [u8; 16] = [0; 16];

/// The harness - wraps our target function for LibAFL
/// This is what gets called on each fuzzing iteration
fn harness(input: &BytesInput) -> ExitKind {
    // Store target_bytes to avoid lifetime issues
    let target_bytes = input.target_bytes();
    let bytes = target_bytes.as_slice();

    // Simple coverage simulation: hash of first few bytes
    unsafe {
        COVERAGE_MAP[0] = bytes.first().copied().unwrap_or(0);
        if bytes.len() > 1 {
            COVERAGE_MAP[1] = bytes[1];
        }
        if bytes.len() > 4 {
            COVERAGE_MAP[2] = if &bytes[0..4] == b"FUZZ" { 1 } else { 0 };
        }
        if bytes.len() > 100 {
            COVERAGE_MAP[3] = 1;
        }
    }

    // Run the target
    match parse_input(bytes) {
        Ok(_) => ExitKind::Ok,
        Err(_) => ExitKind::Crash,
    }
}

fn main() -> Result<(), Error> {
    println!("🚀 Starting simple LibAFL fuzzer");
    println!("📖 This fuzzer will find the buffer overflow in parse_input()");
    println!();

    // Step 1: Create observer
    // This watches the coverage map during execution
    #[allow(static_mut_refs)]
    let observer = unsafe {
        StdMapObserver::new("coverage", &mut COVERAGE_MAP)
    };

    // Step 2: Create feedback
    // This decides if an input is interesting based on coverage
    let mut feedback = MaxMapFeedback::new(&observer);

    // Step 3: Create objective (what we're looking for)
    // In this case, we want crashes
    let mut objective = CrashFeedback::new();

    // Step 4: Create state
    // This is the fuzzer's memory - holds corpus, solutions, etc.
    let mut state = StdState::new(
        StdRand::with_seed(current_nanos()),  // Random number generator
        InMemoryCorpus::new(),                // Corpus of interesting inputs
        OnDiskCorpus::new("./crashes")?,      // Where to save crashes
        &mut feedback,                         // Feed feedback
        &mut objective,                        // Feed objective
    )?;

    // Step 5: Create monitor
    // This displays statistics
    let monitor = SimpleMonitor::new(|status| {
        println!("{}", status);
    });

    // Step 6: Create event manager
    // This handles communication (simple version for single-core)
    let mut event_manager = SimpleEventManager::new(monitor);

    // Step 7: Create scheduler
    // This picks which input from corpus to mutate next
    let scheduler = QueueScheduler::new();

    // Step 8: Create fuzzer
    // This orchestrates everything
    let mut fuzzer = StdFuzzer::new(scheduler, feedback, objective);

    // Step 9: Create executor
    // This actually runs the harness
    // Wrap harness in a closure to avoid lifetime issues
    let mut harness_fn = |input: &BytesInput| harness(input);
    let mut executor = InProcessExecutor::new(
        &mut harness_fn,
        tuple_list!(observer),
        &mut fuzzer,
        &mut state,
        &mut event_manager,
    )?;

    // Step 10: Add initial seed input
    let seed_input = BytesInput::new(b"SEED".to_vec());
    fuzzer.add_input(&mut state, &mut executor, &mut event_manager, seed_input)?;

    // Step 11: Create mutational stage
    // This mutates inputs
    let mutator = HavocScheduledMutator::new(havoc_mutations());
    let mut stages = tuple_list!(StdMutationalStage::new(mutator));

    println!("✅ Fuzzer initialized successfully!");
    println!("🔍 Running fuzzing loop...");
    println!("   Press Ctrl+C to stop");
    println!();

    // Step 12: Run the fuzzing loop!
    fuzzer.fuzz_loop(&mut stages, &mut executor, &mut state, &mut event_manager)?;

    Ok(())
}
```

## Step 5: Build and Run

```bash
cargo build --release
./target/release/fuzzer
```

You should see output like:

```
🚀 Starting simple LibAFL fuzzer
📖 This fuzzer will find the buffer overflow in parse_input()

✅ Fuzzer initialized successfully!
🔍 Running fuzzing loop...
   Press Ctrl+C to stop

[Stats] corpus: 15, objectives: 0, executions: 1234, exec/sec: 1234
[Stats] corpus: 23, objectives: 1, executions: 5678, exec/sec: 2345
```

When `objectives: 1`, your fuzzer found the crash! 🎉

Check the `crashes/` directory for the crashing input.

## Understanding the Code: Type Analysis

Let's trace the types through the code to reinforce Lab 1:

### The Harness

```rust
fn harness(input: &BytesInput) -> ExitKind {
    //         ^^^^^^^^^^^^
    //         This is our `I` type!
```

**Type**: `I = BytesInput`

### The Observer

```rust
let observer = StdMapObserver::new("coverage", &mut COVERAGE_MAP);
//  ^^^^^^^^
//  This is part of our `OT` (ObserversTuple)
```

**Type**: `OT = (StdMapObserver<'static, u8, false>,)` (a single-element tuple)

### The Feedback

```rust
let mut feedback = MaxMapFeedback::new(&observer);
//      ^^^^^^^^
//      This is our `F` type
```

**Type**: `F = MaxMapFeedback<BytesInput, StdMapObserver<...>, ...>`

### The State

```rust
let mut state = StdState::new(...);
//      ^^^^^
//      This is our `S` type
```

**Type**: `S = StdState<BytesInput, InMemoryCorpus<BytesInput>, ...>`

Notice how `BytesInput` appears everywhere? All components must agree on the input type!

### The Executor

```rust
let mut executor = InProcessExecutor::new(
    &mut harness,
    tuple_list!(observer),  // <-- OT
    &mut fuzzer,            // <-- Z
    &mut state,             // <-- S
    &mut event_manager,     // <-- EM
)?;
```

See how all the pieces come together? The types ensure they're compatible!

## Common Compilation Errors

### Error 1: "trait bounds not satisfied"

```
error[E0277]: the trait bound `StdState<..>: HasCorpus` is not satisfied
```

**Cause**: State doesn't have all required capabilities

**Fix**: Make sure you're using `StdState` which implements all necessary traits

---

### Error 2: "expected struct `BytesInput`, found `PacketInput`"

```
error[E0308]: mismatched types
```

**Cause**: You used different input types in different places

**Fix**: Use the same input type everywhere:
```rust
// BAD
let state = StdState::new<PacketInput, ...>(...);
let harness = |input: &BytesInput| { ... };  // ← Mismatch!

// GOOD
let state = StdState::new<BytesInput, ...>(...);
let harness = |input: &BytesInput| { ... };  // ← Match!
```

---

### Error 3: "observer not found in this scope"

```
error[E0425]: cannot find value `observer` in this scope
```

**Cause**: You're using `observer` after moving it

**Fix**: Observers are moved into tuples. Clone or restructure:
```rust
// BAD
let observer = StdMapObserver::new(...);
let feedback = MaxMapFeedback::new(&observer);
let executor = InProcessExecutor::new(..., tuple_list!(observer), ...);
//                                                      ^^^^^^^^
//                                                      Moved here!

// GOOD
let observer = StdMapObserver::new(...);
let mut feedback = MaxMapFeedback::new(&observer);  // Borrows it
let executor = InProcessExecutor::new(..., tuple_list!(observer), ...);
```

## Exercises

### Exercise 1: Add a Timeout Observer

Add a `TimeObserver` to track execution time:

```rust
use libafl::observers::TimeObserver;

let time_observer = TimeObserver::new("time");
let observers = tuple_list!(coverage_observer, time_observer);
//                          ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
//                          Now OT is a 2-element tuple!
```

**Challenge**: Update the executor to use both observers

<details>
<summary>Hint</summary>

You'll need to pass both observers to the executor's tuple_list!

</details>

---

### Exercise 2: Use a Different Corpus

Replace `InMemoryCorpus` with `OnDiskCorpus` to save inputs to disk:

```rust
let corpus = OnDiskCorpus::new("./corpus")?;
```

**Question**: How does this change the `S` type?

<details>
<summary>Answer</summary>

The type changes from:
```rust
S = StdState<BytesInput, InMemoryCorpus<BytesInput>, ...>
```

To:
```rust
S = StdState<BytesInput, OnDiskCorpus<BytesInput>, ...>
```

LibAFL's generics let you swap corpus implementations without changing other code!

</details>

---

### Exercise 3: Find the Bug Faster

Modify the seed input to help the fuzzer find the bug faster:

```rust
state.load_initial_inputs(
    ...,
    &[BytesInput::new(b"FU".to_vec())],  // Closer to "FUZZ"!
)?;
```

**Experiment**: Try different seeds and see which helps the fuzzer converge faster

---

## Understanding `tuple_list!`

You might wonder: **Why `tuple_list!(observer)` instead of just `observer`?**

LibAFL uses tuples to handle **multiple observers/feedbacks**:

```rust
// One observer
tuple_list!(observer1)
// ↓ expands to
(observer1,)

// Two observers
tuple_list!(observer1, observer2)
// ↓ expands to
(observer1, observer2)

// Three observers
tuple_list!(observer1, observer2, observer3)
// ↓ expands to
(observer1, observer2, observer3)
```

This allows the type system to track exactly which observers you have!

**The type**:
```rust
// One observer
OT = (StdMapObserver,)

// Two observers
OT = (StdMapObserver, TimeObserver)

// This is still type-safe!
```

## Key Takeaways

1. **All fuzzers follow the same structure**: Harness → Observers → Feedback → State → Fuzzer → Executor → Stages → Loop

2. **Types must match**: If State uses `BytesInput`, everything must use `BytesInput`

3. **Tuples allow composition**: Multiple observers/feedbacks without losing type safety

4. **Start simple**: Use standard types (`StdState`, `BytesInput`, etc.) before customizing

5. **The compiler is your friend**: Trait bound errors tell you exactly what's missing

## What's Next?

You now have a working fuzzer! But it's very basic:
- Simple coverage tracking (not real instrumentation)
- Single-core only
- Basic mutations

In the next lab, we'll add **real coverage feedback** and understand how observers and feedback interact.

👉 **Continue to [Lab 3: Adding Feedback and Observers](../lab-03-feedback-observers/README.md)**

---

## Troubleshooting

**Fuzzer doesn't find the bug?**
- Make sure your seed input is close to triggering the bug path
- Check that COVERAGE_MAP is being updated correctly

**Compiler errors about trait bounds?**
- Jump to [Lab 5: Debugging Trait Bound Errors](../lab-05-debugging/README.md)
- Double-check that all your types match (especially input types)

**Crashes directory is empty?**
- The bug might not have been found yet (let it run longer)
- Check that objective is CrashFeedback

## Additional Resources

- [LibAFL Executor Documentation](https://docs.rs/libafl/latest/libafl/executors/index.html)
- [LibAFL State Documentation](https://docs.rs/libafl/latest/libafl/state/index.html)
- [In-Process Execution Blog Post](https://www.atredis.com/blog/2023/12/4/a-libafl-introductory-workshop)
