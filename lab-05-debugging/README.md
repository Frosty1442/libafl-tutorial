# Lab 5: Debugging Trait Bound Errors

## Overview

**Duration**: 60 minutes (reference guide)
**Difficulty**: All levels
**Use**: Reference this whenever you're stuck

## Goals

By the end of this lab, you will:
- ✅ Have a systematic process for debugging trait errors
- ✅ Know how to read and understand compiler error messages
- ✅ Recognize common error patterns and their solutions
- ✅ Use debugging tools like `cargo expand` and `rust-analyzer`
- ✅ Build intuition for finding the root cause quickly

## The "Type Detective" Methodology

When you hit a trait bound error, follow these steps:

```
1. DON'T PANIC → Read the error carefully
2. IDENTIFY → What trait is missing? What type is wrong?
3. LOCATE → Where is the constraint coming from?
4. PROPAGATE → Does this bound need to propagate?
5. FIX → Add the bound or fix the type
6. VERIFY → Compile and check if new errors appear
```

Let's go through each step with examples.

---

## Step 1: DON'T PANIC → Read the Error

Rust error messages are **very informative** but can be overwhelming. Here's how to read them:

### Example Error

```
error[E0277]: the trait bound `MyExecutor<...>: Executor<SimpleEventManager<...>, BytesInput, StdState<...>, StdFuzzer<...>>` is not satisfied
   --> src/main.rs:123:45
    |
123 |     let mut executor = MyExecutor::new(...);
    |                        ^^^^^^^^^^^^^^^^^^^ the trait `Executor<SimpleEventManager<...>, BytesInput, StdState<...>, StdFuzzer<...>>` is not implemented for `MyExecutor<...>`
    |
    = help: the following other types implement trait `Executor<EM, I, S, Z>`:
              <InProcessExecutor<H, OT> as Executor<EM, I, S, Z>>
              <ForkserverExecutor<...> as Executor<EM, I, S, Z>>
    = note: required for `MyExecutor<...>` to implement `Executor<SimpleEventManager<...>, BytesInput, StdState<...>, StdFuzzer<...>>`
```

### How to Read It

```
error[E0277]: the trait bound `X: Trait<...>` is not satisfied
              ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
              WHAT'S WRONG: X doesn't implement Trait

   --> src/main.rs:123:45
       ^^^^^^^^^^^^^^^
       WHERE: Line 123, column 45

    |
123 |     let mut executor = MyExecutor::new(...);
    |                        ^^^^^^^^^^^^^^^^^^^
                             WHERE IN YOUR CODE

the trait `Executor<...>` is not implemented for `MyExecutor<...>`
            ^^^^^^^^^^^                          ^^^^^^^^^^^
            MISSING TRAIT                        PROBLEMATIC TYPE

= help: the following other types implement trait `Executor<EM, I, S, Z>`:
        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
        EXAMPLES OF TYPES THAT DO IMPLEMENT IT (for reference)

= note: required for `MyExecutor<...>` to implement `Executor<...>`
        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
        WHY IT'S NEEDED
```

**Your action**: Focus on:
1. **What trait** is missing? (`Executor`)
2. **What type** doesn't implement it? (`MyExecutor`)
3. **Where** in your code? (Line 123)

---

## Step 2: IDENTIFY → What's Missing?

### Pattern 1: Trait Not Implemented

```
error[E0277]: the trait bound `MyType: SomeTrait` is not satisfied
```

**Meaning**: You need to implement `SomeTrait` for `MyType`

**Solution**:
```rust
impl SomeTrait for MyType {
    // Implement required methods
}
```

---

### Pattern 2: Trait Bound Not Satisfied on Generic

```
error[E0277]: the trait bound `S: HasCorpus` is not satisfied
```

**Meaning**: Your generic type `S` doesn't have the required capability

**Solution**: Add the bound where you use `S`:

```rust
// If you have:
impl<S> MyTrait for MyType<S> {
    // ...
}

// Change to:
impl<S> MyTrait for MyType<S>
where
    S: HasCorpus,  // ← Add the bound
{
    // ...
}
```

---

### Pattern 3: Associated Type Mismatch

```
error[E0271]: type mismatch resolving `<EM as EventManager>::State == StdState<...>`
    expected struct `StdState<BytesInput, ...>`
       found struct `StdState<PacketInput, ...>`
```

**Meaning**: Associated types don't match (different input types here)

**Solution**: Use the same types everywhere:

```rust
// BAD
let state: StdState<BytesInput, ...> = ...;
let event_mgr: SimpleEventManager<StdState<PacketInput, ...>> = ...;
//                                                ^^^^^^^^^^^^
//                                                Different input type!

// GOOD
let state: StdState<BytesInput, ...> = ...;
let event_mgr: SimpleEventManager<StdState<BytesInput, ...>> = ...;
//                                             ^^^^^^^^^^
//                                             Matching!
```

---

### Pattern 4: Lifetime Error

```
error[E0623]: lifetime mismatch
```

**Meaning**: Borrowed data doesn't live long enough

**Solution**: Add lifetime parameters:

```rust
// BAD
pub struct MyExecutor<H, I, S> {
    borrowed_data: &Vec<u8>,  // ← Missing lifetime
}

// GOOD
pub struct MyExecutor<'a, H, I, S> {
    borrowed_data: &'a Vec<u8>,  // ← Added lifetime
}
```

---

## Step 3: LOCATE → Where's the Constraint?

Use the error message to trace **where the bound is required**:

```
= note: required because of the requirements on the impl of `Executor<...>` for `MyExecutor<...>`
        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
        The Executor trait requires this bound

= note: required by a bound in `StdFuzzer::fuzz_loop`
        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
        The fuzz_loop method needs Executor to be implemented
```

### Common Sources of Constraints

1. **Trait definitions**:
   ```rust
   pub trait Executor<EM, I, S, Z>
   where
       S: State,  // ← Constraint comes from here
   ```

2. **Function signatures**:
   ```rust
   pub fn fuzz_loop<E>(executor: &mut E)
   where
       E: Executor<...> + HasObservers,  // ← Constraint comes from here
   ```

3. **Struct fields**:
   ```rust
   pub struct MyStruct<S> {
       state: S,  // S must implement State to be usable
   }
   ```

---

## Step 4: PROPAGATE → Does This Bound Need to Propagate?

**Key insight**: If a component `A` uses component `B`, and `B` requires a trait bound, then `A` must propagate that bound.

### Example: Propagating Bounds

```rust
// The Executor trait requires S: State
pub trait Executor<EM, I, S, Z>
where
    S: State,  // ← Bound defined here
{
    fn run_target(&mut self, state: &mut S, ...) -> ...;
}

// Your executor uses S, so it must propagate the bound
pub struct MyExecutor<I, S> {
    phantom: PhantomData<(I, S)>,
}

// You MUST add S: State here too!
impl<EM, I, S, Z> Executor<EM, I, S, Z> for MyExecutor<I, S>
where
    S: State,  // ← Bound propagated here
    // ... other bounds
{
    // ...
}
```

**Rule of thumb**: If you use a generic type in your struct/impl, you must include **all bounds** that any trait you implement requires.

---

## Step 5: FIX → Apply the Solution

### Fix Strategy 1: Add Missing Trait Implementation

```rust
// Error: MyType doesn't implement Display
impl std::fmt::Display for MyType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MyType")
    }
}
```

---

### Fix Strategy 2: Add Trait Bound to Generic

```rust
// Before
impl<S> MyTrait for MyType<S> {
    // Error: S doesn't have required capabilities
}

// After
impl<S> MyTrait for MyType<S>
where
    S: State + HasCorpus + HasRand,  // ← Added bounds
{
    // Now compiles!
}
```

---

### Fix Strategy 3: Fix Type Mismatch

```rust
// Before
let state: StdState<BytesInput, ...> = ...;
let executor: MyExecutor<PacketInput, ...> = ...;  // Mismatch!

// After
let state: StdState<BytesInput, ...> = ...;
let executor: MyExecutor<BytesInput, ...> = ...;  // Match!
```

---

### Fix Strategy 4: Add Lifetime Parameters

```rust
// Before
pub struct MyExecutor<H, I, S> {
    borrowed: &SomeData,  // Error: missing lifetime
}

// After
pub struct MyExecutor<'a, H, I, S> {
    borrowed: &'a SomeData,  // Fixed!
}

// And propagate to impl blocks
impl<'a, H, I, S> MyExecutor<'a, H, I, S> {
    // ...
}
```

---

## Step 6: VERIFY → Check for New Errors

After fixing one error, you might reveal another! **This is normal.**

### Example Cascade

```
Fix 1: Add S: State bound
   ↓
New error: S: HasCorpus not satisfied
   ↓
Fix 2: Add S: HasCorpus bound
   ↓
New error: S: HasRand not satisfied
   ↓
Fix 3: Add S: HasRand bound
   ↓
✅ Compiles!
```

**Pro tip**: Add all likely bounds at once:

```rust
impl<S> MyTrait for MyType<S>
where
    S: State + HasCorpus + HasRand + HasSolutions,  // ← All common bounds
{
    // Likely to compile first try!
}
```

---

## Common Error Patterns and Solutions

### Error Pattern 1: "ObserversTuple not satisfied"

```
error[E0277]: the trait bound `StdMapObserver<...>: ObserversTuple<...>` is not satisfied
```

**Problem**: You passed a single observer instead of a tuple

**Solution**:
```rust
// WRONG
let executor = InProcessExecutor::new(..., observer, ...);

// RIGHT
let executor = InProcessExecutor::new(..., tuple_list!(observer), ...);
```

---

### Error Pattern 2: "State doesn't implement HasX"

```
error[E0277]: the trait bound `StdState<...>: HasClientPerfMonitor` is not satisfied
```

**Problem**: Your state doesn't have required capability

**Solution**: Check if you're using the right state type:

```rust
// Use StdState which implements most traits
let state = StdState::new(...);

// Or add the missing component to your custom state
impl<I, C, R, SC> HasClientPerfMonitor for MyState<I, C, R, SC> {
    fn client_perfmon_mut(&mut self) -> &mut ClientPerfMonitor {
        &mut self.perfmon
    }
    // ... other methods
}
```

---

### Error Pattern 3: "Type mismatch on Input"

```
error[E0308]: mismatched types
  expected struct `BytesInput`
     found struct `PacketInput`
```

**Problem**: Different input types in different places

**Solution**: Use the same input type everywhere:

```rust
// Check all these match:
let state: StdState<BytesInput, ...> = ...;          // BytesInput
let executor: MyExecutor<BytesInput, ...> = ...;     // BytesInput
let harness = |input: &BytesInput| { ... };          // BytesInput
```

---

### Error Pattern 4: "Expected X type parameters, found Y"

```
error[E0107]: struct takes 4 generic arguments but 3 were supplied
```

**Problem**: Wrong number of generic parameters

**Solution**: Count the parameters in the struct definition:

```rust
pub struct MyExecutor<H, OT, I, S> {  // ← 4 parameters
    // ...
}

// All usages must have 4:
impl<H, OT, I, S> MyExecutor<H, OT, I, S> {  // ← Must match
    // ...
}
```

---

### Error Pattern 5: "Cycle detected"

```
error[E0391]: cycle detected when computing type of `MyExecutor`
```

**Problem**: Circular type dependencies

**Solution**: Use `PhantomData` for types you don't actually store:

```rust
// BAD
pub struct MyExecutor<I, S> {
    // I and S not used → cycle
}

// GOOD
pub struct MyExecutor<I, S> {
    phantom: PhantomData<(I, S)>,  // ← Tells compiler we use them
}
```

---

## Debugging Tools

### Tool 1: `cargo expand`

Shows what your macros expand to:

```bash
cargo install cargo-expand
cargo expand > expanded.rs
```

**Use when**: You're using `tuple_list!` or other macros and want to see the actual types

---

### Tool 2: `rust-analyzer` (VS Code)

Hover over types to see their full signature:

```rust
let state = StdState::new(...);
//  ^^^^^ Hover here to see:
//  StdState<BytesInput, InMemoryCorpus<BytesInput>, RomuDuoJrRand, OnDiskCorpus<BytesInput>>
```

**Use when**: You want to know what type something actually is

---

### Tool 3: Explicit Type Annotations

Force the compiler to tell you types:

```rust
// This will error, but the error shows the actual type!
let state = StdState::new(...);
let _: () = state;  // ← Forces error showing type
```

**Use when**: You're not sure what type something is

---

### Tool 4: `cargo check` (Faster than `cargo build`)

```bash
cargo check
```

**Use when**: You want quick feedback without building

---

### Tool 5: Read the Docs!

```bash
cargo doc --open
```

Opens the documentation for your dependencies.

**Use when**: You want to see trait bounds for a specific type

---

## Real-World Debugging Example

Let's debug a complex error step-by-step:

### The Error

```rust
error[E0277]: the trait bound `CustomExecutor<[closure@src/main.rs:45:23], (StdMapObserver<u8>,), BytesInput, StdState<...>>: Executor<SimpleEventManager<...>, BytesInput, StdState<...>, StdFuzzer<...>>` is not satisfied
```

### Step 1: DON'T PANIC

**Breathe.** This is solvable.

### Step 2: IDENTIFY

- **Missing trait**: `Executor<...>`
- **Problematic type**: `CustomExecutor<...>`
- **Location**: line 45, column 23

### Step 3: LOCATE

Let's check if we implemented `Executor`:

```rust
// My code
impl<H, OT, I, S> Executor<EM, I, S, Z> for CustomExecutor<H, OT, I, S>
//   ^^^^^^^^^^^^                           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
//   Generics in impl                       Our type

// Wait... we use EM and Z but didn't declare them!
```

**Found the problem!** Missing generic parameters in `impl`.

### Step 4: PROPAGATE

We need to add `EM` and `Z` to the `impl` generics:

```rust
impl<EM, H, OT, I, S, Z> Executor<EM, I, S, Z> for CustomExecutor<H, OT, I, S>
//   ^^^^^^^^^^^^^^^^^                              ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
//   Now includes EM and Z                          Our type (unchanged)
```

### Step 5: FIX

Add the bounds:

```rust
impl<EM, H, OT, I, S, Z> Executor<EM, I, S, Z> for CustomExecutor<H, OT, I, S>
where
    EM: EventManager<State = S>,
    H: FnMut(&I) -> ExitKind,
    OT: ObserversTuple<I, S>,
    I: Input,
    S: State,
    Z: Fuzzer<EM, I, S>,
{
    // ...
}
```

### Step 6: VERIFY

```bash
cargo check
```

✅ Compiles!

---

## The "Bounds Checklist" for Custom Executors

Use this checklist when implementing `Executor`:

```rust
pub struct MyExecutor</* list generics */> {
    // ...
}

// ✅ Checklist:
impl</* ✓ EM, ✓ Z, ✓ ...all struct generics */> Executor<EM, I, S, Z> for MyExecutor</* struct generics */>
where
    EM: EventManager<State = S>,  // ✓ EventManager bound
    I: Input,                      // ✓ Input bound
    S: State,                      // ✓ State bound
    Z: Fuzzer<EM, I, S>,          // ✓ Fuzzer bound
    // ✓ All struct-specific bounds (H: FnMut, etc.)
{
    // ...
}
```

---

## Emergency Procedures

### When All Else Fails

1. **Start from a working example**: Copy a working fuzzer and modify incrementally

2. **Simplify**: Remove custom components, use standard types:
   - `BytesInput` instead of custom input
   - `StdState` instead of custom state
   - `InProcessExecutor` instead of custom executor

3. **Ask for help**:
   - LibAFL Discord
   - GitHub Issues
   - Include **full error message** and **minimal reproduction**

4. **Take a break**: Sometimes stepping away helps!

---

## Key Takeaways

1. **Read errors carefully**: Rust tells you exactly what's wrong

2. **Identify the pattern**: Most errors fall into common categories

3. **Propagate bounds**: If you use a generic, propagate its bounds

4. **Check type consistency**: All components must use the same input/state types

5. **Use tools**: `cargo expand`, rust-analyzer, explicit type annotations

6. **Iterate**: Fix one error, check for the next

7. **Build intuition**: After a few errors, patterns become obvious

## Quick Reference: Common Fixes

| Error | Likely Fix |
|-------|-----------|
| `ObserversTuple not satisfied` | Use `tuple_list!(observer)` |
| `State doesn't implement HasX` | Add bound: `S: HasX` |
| `Type mismatch on Input` | Use same input type everywhere |
| `Executor not implemented` | Check `impl` generics include `EM` and `Z` |
| `Expected X params, found Y` | Count params in struct definition |
| `Cycle detected` | Add `PhantomData` for unused generics |
| `Lifetime error` | Add lifetime parameter: `'a` |
| `Associated type mismatch` | Check `EventManager<State = S>` |

---

## What's Next?

You now have the debugging skills to tackle any LibAFL error! Let's put everything together in a real-world fuzzer.

👉 **Continue to [Lab 6: Building a Real-World Fuzzer](../lab-06-real-world/README.md)**

---

## Additional Resources

- [Rust Error Index](https://doc.rust-lang.org/error-index.html)
- [Rust Compiler Error Explanation](https://doc.rust-lang.org/error-index.html)
- [LibAFL Discord](https://discord.gg/MKY8BZWWjH)
- [LibAFL GitHub Issues](https://github.com/AFLplusplus/LibAFL/issues)
