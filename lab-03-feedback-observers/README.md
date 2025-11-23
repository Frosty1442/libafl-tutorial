# Lab 3: Adding Feedback and Observers

## Overview

**Duration**: 60-90 minutes
**Difficulty**: Intermediate
**Prerequisites**: Lab 1, Lab 2

## Goals

By the end of this lab, you will:
- ✅ Understand how observers collect execution data
- ✅ Know how feedback uses observer data to guide fuzzing
- ✅ Master `ObserversTuple` and `FeedbackTuple` type bounds
- ✅ Debug "trait not satisfied" errors for tuples
- ✅ Combine multiple feedbacks for better fuzzing

## The Observer-Feedback Pipeline

In Lab 2, we glossed over how observers and feedback actually work. Let's dive deep:

```
┌─────────────────────────────────────────────┐
│         FUZZING ITERATION                   │
│                                             │
│  1. Executor runs target with input        │
│                │                            │
│                ▼                            │
│  2. Observers WATCH execution               │
│     ┌──────────────────┐                   │
│     │ MapObserver      │ Tracks coverage   │
│     │ TimeObserver     │ Tracks time       │
│     │ StackObserver    │ Tracks stack      │
│     └──────────────────┘                   │
│                │                            │
│                ▼                            │
│  3. Feedback EXAMINES observer data         │
│     ┌──────────────────┐                   │
│     │ "Did we see new  │                   │
│     │  coverage?"      │ → Interesting!    │
│     │ "Was it fast?"   │ → Interesting!    │
│     └──────────────────┘                   │
│                │                            │
│                ▼                            │
│  4. State is updated                        │
│     - Add to corpus (if interesting)       │
│     - Save as solution (if crash/hang)     │
│                                             │
└─────────────────────────────────────────────┘
```

**Key insight**: Observers are **passive** (just watch), Feedback is **active** (makes decisions).

## Understanding ObserversTuple

### What is ObserversTuple?

It's a **trait** implemented by **tuples of observers**:

```rust
// This trait is implemented for:
()                                    // Zero observers
(O1,)                                 // One observer
(O1, O2)                              // Two observers
(O1, O2, O3)                          // Three observers
// ... and so on
```

### Why Not Vec<Observer>?

You might think: "Why not just use a `Vec` of observers?"

```rust
// Why not this?
let observers: Vec<Box<dyn Observer>> = vec![
    Box::new(MapObserver::new(...)),
    Box::new(TimeObserver::new(...)),
];
```

**Three reasons**:

1. **Performance**: Tuples are zero-cost — no heap allocation, no dynamic dispatch
2. **Type Safety**: Compiler knows exactly which observers exist
3. **Named Access**: You can get specific observers by type

**Example**:
```rust
let observers = tuple_list!(map_observer, time_observer);

// Later, you can get the map observer by name
let map_obs = observers.match_name("coverage").unwrap();

// Or by type
let map_obs = observers.match_type::<StdMapObserver<...>>().unwrap();
```

### The Type Signature

Remember this from Lab 1?

```rust
impl<OT, S, EM, Z> Executor<EM, BytesInput, S, Z> for MyExecutor<OT, S>
where
    OT: ObserversTuple<BytesInput, S>,
    //  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    //  OT must be a tuple of observers that work with BytesInput and S
```

Let's break it down:

```rust
trait ObserversTuple<I, S>
where
    I: Input,
    S: State,
{
    // Methods for managing multiple observers
    fn pre_exec_all(&mut self, state: &mut S, input: &I) -> Result<(), Error>;
    fn post_exec_all(&mut self, state: &mut S, input: &I) -> Result<(), Error>;
    // ... more methods
}
```

**What it means**: "A collection of observers that can all work with input type `I` and state type `S`"

### Common Error: ObserversTuple Not Satisfied

```rust
error[E0277]: the trait bound `StdMapObserver<...>: ObserversTuple<BytesInput, StdState<...>>` is not satisfied
```

**Problem**: You passed a **single observer** instead of a **tuple**:

```rust
// WRONG
let executor = InProcessExecutor::new(
    &mut harness,
    observer,  // ← Single observer, not a tuple!
    ...,
)?;

// RIGHT
let executor = InProcessExecutor::new(
    &mut harness,
    tuple_list!(observer),  // ← Now it's a tuple!
    ...,
)?;
```

**Remember**: Even for one observer, use `tuple_list!(observer)` to create a 1-tuple: `(observer,)`

## Understanding Feedback

### What is Feedback?

Feedback examines observer data and decides: **"Is this input interesting?"**

```rust
trait Feedback<I, S>
where
    I: Input,
    S: State,
{
    /// Called after execution to judge if input is interesting
    fn is_interesting(
        &mut self,
        state: &mut S,
        manager: &mut EM,
        input: &I,
        observers: &OT,
        exit_kind: &ExitKind,
    ) -> Result<bool, Error>;

    // ... more methods
}
```

### Types of Feedback

#### 1. MaxMapFeedback (Coverage-Based)

**Tracks**: New code coverage

```rust
let mut feedback = MaxMapFeedback::new(&map_observer);
```

**How it works**:
- Looks at coverage map from `MapObserver`
- Returns `true` if any byte in the map increased
- This means "we hit new code!" → interesting!

**Type signature**:
```rust
impl<I, S, T> Feedback<I, S> for MaxMapFeedback<I, S, T>
where
    I: Input,
    S: State,
    T: AsRef<[u8]> + AsMut<[u8]>,  // Coverage map type
{
    // ...
}
```

---

#### 2. TimeFeedback (Speed-Based)

**Tracks**: Fast executions

```rust
let mut feedback = TimeFeedback::new(&time_observer);
```

**How it works**:
- Looks at execution time from `TimeObserver`
- Returns `true` if execution was faster than usual
- Useful for finding performance issues

---

#### 3. CrashFeedback (Objective)

**Tracks**: Crashes/bugs

```rust
let mut objective = CrashFeedback::new();
```

**How it works**:
- Looks at `exit_kind`
- Returns `true` if exit kind is `Crash` or `Timeout`
- Used as "objective" (goal) rather than regular feedback

---

#### 4. CombinedFeedback (Multiple Criteria)

**Combines**: Multiple feedbacks with logic

```rust
use libafl::feedbacks::CombinedFeedback;

let feedback = CombinedFeedback::new(
    feedback1,
    feedback2,
);
```

**How it works**:
- Returns `true` if ANY child feedback says "interesting"
- Allows multi-criteria decisions

## Practical Example: Multiple Observers and Feedbacks

Let's build a fuzzer with:
- Coverage feedback (find new code)
- Time feedback (find fast paths)
- Crash objective (find bugs)

```rust
use libafl::{
    feedbacks::{CombinedFeedback, CrashFeedback, MaxMapFeedback, TimeFeedback},
    observers::{StdMapObserver, TimeObserver},
};

fn main() -> Result<(), Error> {
    // Create observers
    #[allow(static_mut_refs)]
    let map_observer = unsafe {
        StdMapObserver::new("coverage", &mut COVERAGE_MAP)
    };
    let time_observer = TimeObserver::new("time");

    // IMPORTANT: Create feedback BEFORE tupling observers
    // Feedback needs to reference the observer
    let mut feedback = MaxMapFeedback::new(&map_observer);

    // Create objective (crash detection)
    let mut objective = CrashFeedback::new();

    // NOW tuple the observers (they get moved here)
    let observers = tuple_list!(map_observer, time_observer);
    //              ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    //              OT = (StdMapObserver<...>, TimeObserver)

    // Create state
    let mut state = StdState::new(
        StdRand::with_seed(current_nanos()),
        InMemoryCorpus::new(),
        OnDiskCorpus::new("./crashes")?,
        &mut feedback,
        &mut objective,
    )?;

    // ... rest of fuzzer setup (monitor, event manager, scheduler, fuzzer)

    // Create executor with the observers tuple
    let mut harness_fn = |input: &BytesInput| harness(input);
    let mut executor = InProcessExecutor::new(
        &mut harness_fn,
        observers,  // Both observers are used here
        &mut fuzzer,
        &mut state,
        &mut event_manager,
    )?;

    // ... rest of fuzzer setup
}
```

### Type Analysis

Let's trace the types:

```rust
// Observers
let observers = tuple_list!(map_observer, time_observer);
// Type: OT = (StdMapObserver<'static, u8, false>, TimeObserver)

// Feedback
let mut feedback = CombinedFeedback::new(coverage_feedback, time_feedback);
// Type: F = CombinedFeedback<
//              MaxMapFeedback<BytesInput, StdState<...>, ...>,
//              TimeFeedback<BytesInput, StdState<...>>
//           >

// State
let mut state = StdState::new(...);
// Type: S = StdState<
//              BytesInput,
//              InMemoryCorpus<BytesInput>,
//              ...,
//              CombinedFeedback<...>,  // ← Feedback type embedded!
//              CrashFeedback
//           >
```

**Key insight**: The State type is **generic over the feedback type**! This is why changing feedback changes the State type.

## Common Type Errors with Feedback

### Error 1: Feedback Type Mismatch

```rust
error[E0308]: mismatched types
  expected struct `StdState<..., MaxMapFeedback<...>, ...>`
     found struct `StdState<..., TimeFeedback<...>, ...>`
```

**Problem**: You created state with one feedback type, then tried to use a different feedback type.

```rust
// WRONG
let mut feedback1 = MaxMapFeedback::new(...);
let mut state = StdState::new(..., &mut feedback1, ...)?;

let mut feedback2 = TimeFeedback::new(...);  // Different type!
fuzzer.fuzz_loop(..., &mut state, ...)?;     // State expects feedback1 type!

// RIGHT
// Use the same feedback throughout, or use CombinedFeedback from the start
let mut feedback = MaxMapFeedback::new(...);
let mut state = StdState::new(..., &mut feedback, ...)?;
// Use `feedback` everywhere
```

---

### Error 2: Observer Not in Tuple

```rust
error[E0599]: no method named `match_name` found for type `StdMapObserver<...>`
```

**Problem**: You're calling tuple methods on a single observer:

```rust
// WRONG
let observer = StdMapObserver::new("coverage", &mut MAP);
let feedback = MaxMapFeedback::new(observer.match_name("coverage"));
//                                  ^^^^^^^^ Not a tuple!

// RIGHT
let observers = tuple_list!(
    StdMapObserver::new("coverage", &mut MAP)
);
let feedback = MaxMapFeedback::new(
    observers.match_name("coverage").unwrap()
);
```

---

### Error 3: Named Observer Not Found

```rust
thread 'main' panicked at 'called `Option::unwrap()` on a `None` value'
```

**Problem**: You're looking for an observer by name, but it doesn't exist:

```rust
// WRONG
let observer = StdMapObserver::new("cov", &mut MAP);
let feedback = MaxMapFeedback::new(
    observers.match_name("coverage").unwrap()  // ← Name doesn't match!
);

// RIGHT
let observer = StdMapObserver::new("coverage", &mut MAP);
let feedback = MaxMapFeedback::new(
    observers.match_name("coverage").unwrap()  // ← Names match!
);
```

**Pro tip**: Use constants for observer names to avoid typos:

```rust
const COV_OBSERVER_NAME: &str = "coverage";

let observer = StdMapObserver::new(COV_OBSERVER_NAME, &mut MAP);
let feedback = MaxMapFeedback::new(
    observers.match_name(COV_OBSERVER_NAME).unwrap()
);
```

## Exercise 1: Add Multiple Feedbacks

Extend Lab 2's fuzzer to use both coverage and time feedback.

**Steps**:
1. Add `TimeObserver` to the observers tuple
2. Create `TimeFeedback`
3. Use `CombinedFeedback` to combine coverage and time feedback
4. Update the state to use combined feedback

<details>
<summary>Solution</summary>

```rust
use libafl::observers::TimeObserver;
use libafl::feedbacks::{CombinedFeedback, TimeFeedback};

// Step 1: Add TimeObserver
let map_observer = unsafe { StdMapObserver::new("coverage", &mut COVERAGE_MAP) };
let time_observer = TimeObserver::new("time");
let observers = tuple_list!(map_observer, time_observer);

// Step 2: Create both feedbacks
let coverage_feedback = MaxMapFeedback::new(
    observers.match_name("coverage").unwrap()
);
let time_feedback = TimeFeedback::new(
    observers.match_name("time").unwrap()
);

// Step 3: Combine them
let mut feedback = CombinedFeedback::new(coverage_feedback, time_feedback);

// Step 4: Use combined feedback in state
let mut objective = CrashFeedback::new();
let mut state = StdState::new(
    rng,
    corpus,
    solutions,
    &mut feedback,  // Combined feedback!
    &mut objective,
)?;

// Rest is the same...
```

</details>

---

## Exercise 2: Debug This Code

What's wrong with this code? How would you fix it?

```rust
let observer1 = StdMapObserver::new("coverage", &mut MAP);
let observer2 = TimeObserver::new("time");

let feedback = MaxMapFeedback::new(&observer1);
let mut objective = CrashFeedback::new();

let mut state = StdState::new(
    rng,
    corpus,
    solutions,
    &mut feedback,
    &mut objective,
)?;

let mut executor = InProcessExecutor::new(
    &mut harness,
    tuple_list!(observer1, observer2),  // ← Moved here!
    &mut fuzzer,
    &mut state,
    &mut event_manager,
)?;

// Later...
let feedback2 = MaxMapFeedback::new(&observer1);  // ← ERROR!
```

<details>
<summary>Answer</summary>

**Problem**: `observer1` was moved into the `tuple_list!`, so it can't be used again.

**Fix**: Get the observer reference from the tuple, or restructure to avoid moving:

```rust
let map_observer = StdMapObserver::new("coverage", &mut MAP);
let time_observer = TimeObserver::new("time");

let observers = tuple_list!(map_observer, time_observer);

// Create feedback using reference from tuple
let mut feedback = MaxMapFeedback::new(
    observers.match_name("coverage").unwrap()
);

let mut objective = CrashFeedback::new();

let mut state = StdState::new(
    rng,
    corpus,
    solutions,
    &mut feedback,
    &mut objective,
)?;

let mut executor = InProcessExecutor::new(
    &mut harness,
    observers,  // Observers moved here
    &mut fuzzer,
    &mut state,
    &mut event_manager,
)?;

// Now you can't create feedback2 because observers are moved,
// but you also don't need to - feedback already exists!
```

**Lesson**: Create all your feedbacks BEFORE moving observers into the executor.

</details>

---

## Exercise 3: Custom Observer

Create a custom observer that tracks the maximum input size processed:

```rust
use libafl::observers::{Observer, ObserversTuple};

#[derive(Debug)]
struct MaxSizeObserver {
    name: String,
    max_size: usize,
}

impl MaxSizeObserver {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            max_size: 0,
        }
    }
}

// TODO: Implement Observer trait
impl<I, S> Observer<I, S> for MaxSizeObserver
where
    I: Input + HasTargetBytes,
    S: State,
{
    fn pre_exec(&mut self, _state: &mut S, input: &I) -> Result<(), Error> {
        let size = input.target_bytes().as_slice().len();
        if size > self.max_size {
            self.max_size = size;
            println!("New max size: {}", size);
        }
        Ok(())
    }

    fn post_exec(&mut self, _state: &mut S, _input: &I, _exit_kind: &ExitKind) -> Result<(), Error> {
        Ok(())
    }
}

// TODO: Implement Named trait so it can be found in tuple
use libafl::Named;

impl Named for MaxSizeObserver {
    fn name(&self) -> &str {
        &self.name
    }
}
```

**Challenge**: Add this observer to Lab 2's fuzzer and verify it works!

---

## Advanced: FeedbackTuple

Just like observers, you can have **multiple feedbacks** in a tuple:

```rust
let feedback = tuple_list!(
    MaxMapFeedback::new(...),
    TimeFeedback::new(...),
);
```

This is an alternative to `CombinedFeedback`:

```rust
// Option 1: CombinedFeedback (OR logic)
let feedback = CombinedFeedback::new(feedback1, feedback2);

// Option 2: Tuple (OR logic, more flexible)
let feedback = tuple_list!(feedback1, feedback2);
```

Both work similarly, but tuples allow more complex composition.

## Key Takeaways

1. **Observers watch, Feedback decides**: Observers passively collect data, Feedback actively makes decisions

2. **Use tuple_list! for observers**: Even for one observer, use `tuple_list!(observer)`

3. **Create feedbacks before moving observers**: Once observers go into executor, you can't reference them

4. **Types propagate**: Changing feedback changes State type, which affects everything

5. **Name your observers consistently**: Use constants to avoid typos

6. **Combine feedbacks carefully**: Understand if you need AND or OR logic

## Debugging Checklist

When you hit observer/feedback errors:

- [ ] Did you use `tuple_list!()` for observers?
- [ ] Are observer names consistent?
- [ ] Did you create feedbacks before moving observers?
- [ ] Does your State type match your Feedback type?
- [ ] Are all components using the same Input type?

## What's Next?

You now understand how LibAFL observes execution and makes decisions! Next, we'll tackle the most complex piece: **custom executors**.

👉 **Continue to [Lab 4: Custom Executors and Complex Type Bounds](../lab-04-custom-executor/README.md)**

---

## Additional Resources

- [LibAFL Observer Trait Docs](https://docs.rs/libafl/latest/libafl/observers/trait.Observer.html)
- [LibAFL Feedback Trait Docs](https://docs.rs/libafl/latest/libafl/feedbacks/trait.Feedback.html)
- [ObserversTuple Implementation](https://docs.rs/libafl/latest/libafl/observers/trait.ObserversTuple.html)
