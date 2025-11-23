# LibAFL Quick Reference Card

Print this out and keep it by your desk!

## Core Type Parameters

| Letter | Full Name | Purpose | Common Traits |
|--------|-----------|---------|---------------|
| `I` | Input | Data fed to target | `Input`, `HasTargetBytes` |
| `S` | State | Fuzzer memory/brain | `State`, `HasCorpus`, `HasRand` |
| `EM` | EventManager | Multi-core coordinator | `EventManager<State = S>` |
| `Z` | Fuzzer | Main orchestrator | `Fuzzer<EM, I, S>` |
| `E` | Executor | Runs the target | `Executor<EM, I, S, Z>` |
| `OT` | ObserversTuple | Watches execution | `ObserversTuple<I, S>` |
| `F`/`OF` | Feedback | Judges "interesting" | `Feedback<I, S>` |
| `H` | Harness | Target function | `FnMut(&I) -> ExitKind` |
| `M` | Mutator | Modifies inputs | `Mutator<I, S>` |
| `CS` | Scheduler | Picks corpus entries | `Scheduler<I, S>` |

## Essential Type Bounds

### For Custom Executors
```rust
impl<EM, H, I, S, Z> Executor<EM, I, S, Z> for MyExecutor<H, I, S>
where
    EM: EventManager<State = S>,
    H: FnMut(&I) -> ExitKind,
    I: Input,
    S: State,
    Z: Fuzzer<EM, I, S>,
```

### For Custom Feedback
```rust
impl<I, S> Feedback<I, S> for MyFeedback
where
    I: Input,
    S: State,
```

### For Custom Observers
```rust
impl<I, S> Observer<I, S> for MyObserver
where
    I: Input,
    S: State,
```

## Common Patterns

### Pattern: Multiple Observers
```rust
let observers = tuple_list!(observer1, observer2, observer3);
```

### Pattern: Combined Feedback
```rust
let feedback = CombinedFeedback::new(feedback1, feedback2);
```

### Pattern: Getting Observer by Name
```rust
let obs = observers.match_name("coverage").unwrap();
```

### Pattern: Type Aliases
```rust
type MyState = StdState<BytesInput, InMemoryCorpus<BytesInput>, ...>;
type MyExecutor<H> = InProcessExecutor<H, (StdMapObserver,)>;
```

## Quick Troubleshooting

| Error Message | Likely Cause | Quick Fix |
|---------------|--------------|-----------|
| `ObserversTuple not satisfied` | Single observer, not tuple | Use `tuple_list!(obs)` |
| `State doesn't implement HasX` | Missing trait bound | Add `S: HasX` |
| `Type mismatch` on Input | Different input types | Use same input everywhere |
| `Executor not implemented` | Missing impl generics | Add `EM` and `Z` to impl |
| `Expected X params, found Y` | Wrong generic count | Match struct definition |
| `Cycle detected` | Unused generics | Add `PhantomData<(I, S)>` |
| `Lifetime error` | Missing lifetime | Add `'a` lifetime param |
| `Associated type mismatch` | Types don't match | Check `EM: EventManager<State = S>` |

## Minimal Fuzzer Template

```rust
use libafl::prelude::*;

fn main() -> Result<(), Error> {
    // 1. Observer
    let obs = /* create observer */;

    // 2. Feedback
    let mut feedback = MaxMapFeedback::new(&obs);
    let mut objective = CrashFeedback::new();

    // 3. State
    let mut state = StdState::new(
        StdRand::with_seed(current_nanos()),
        InMemoryCorpus::new(),
        OnDiskCorpus::new("./crashes")?,
        &mut feedback,
        &mut objective,
    )?;

    // 4. Monitor & EventManager
    let mon = SimpleMonitor::new(|s| println!("{}", s));
    let mut mgr = SimpleEventManager::new(mon);

    // 5. Scheduler & Fuzzer
    let scheduler = QueueScheduler::new();
    let mut fuzzer = StdFuzzer::new(scheduler, feedback, objective);

    // 6. Executor
    let mut harness_fn = |input: &BytesInput| harness(input);
    let mut executor = InProcessExecutor::new(
        &mut harness_fn,
        tuple_list!(obs),
        &mut fuzzer,
        &mut state,
        &mut mgr,
    )?;

    // 7. Seeds
    let seed = BytesInput::new(b"seed".to_vec());
    fuzzer.add_input(&mut state, &mut executor, &mut mgr, seed)?;

    // 8. Mutations & Stages
    let mutator = HavocScheduledMutator::new(havoc_mutations());
    let mut stages = tuple_list!(StdMutationalStage::new(mutator));

    // 9. Fuzz!
    fuzzer.fuzz_loop(&mut stages, &mut executor, &mut state, &mut mgr)?;

    Ok(())
}
```

## Common Imports

```rust
// Core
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
    Evaluator,  // For add_input method
    Error,
};

// Utilities
use libafl_bolts::{
    current_nanos,
    rands::StdRand,
    tuples::tuple_list,
    AsSlice,
};
```

## Debugging Checklist

When you hit an error:

- [ ] Read the error message carefully
- [ ] Identify what trait/bound is missing
- [ ] Check if types match everywhere (especially Input type)
- [ ] Ensure `tuple_list!()` is used for observers
- [ ] Verify all generics have appropriate bounds
- [ ] Check that `impl` generics match struct generics
- [ ] Look for missing `PhantomData` for unused types
- [ ] Ensure associated types match (e.g., `EM::State == S`)

## Useful Commands

```bash
# Quick check
cargo check

# See expanded macros
cargo expand

# Build optimized
cargo build --release

# Run tests
cargo test

# Generate docs
cargo doc --open

# Profile
cargo flamegraph --bin fuzzer
```

## Resources

- **LibAFL Docs**: https://docs.rs/libafl/
- **LibAFL Book**: https://aflplus.plus/libafl-book/
- **GitHub**: https://github.com/AFLplusplus/LibAFL
- **Discord**: https://discord.gg/MKY8BZWWjH
- **This Tutorial**: Start at Lab 1!

---

*"Understanding types is 90% of mastering LibAFL"*
