# Lab 4: Custom Executors and Complex Type Bounds

## Overview

**Duration**: 90-120 minutes
**Difficulty**: Advanced
**Prerequisites**: Lab 1, Lab 2, Lab 3

## Goals

By the end of this lab, you will:
- ✅ Understand the `Executor` trait deeply
- ✅ Implement a custom executor from scratch
- ✅ Master complex trait bounds with multiple dependencies
- ✅ Work with associated types and marker traits
- ✅ Handle lifetime parameters correctly

## Why Custom Executors?

LibAFL provides several executors (`InProcessExecutor`, `ForkserverExecutor`, etc.), but sometimes you need custom execution logic:

- **Network targets**: Send inputs over TCP/UDP
- **Emulators**: Execute in QEMU, Unicorn, etc.
- **Hardware**: Fuzz embedded devices
- **Distributed systems**: Test across multiple machines
- **Special sandboxing**: Custom isolation mechanisms

## The Executor Trait

Let's look at the trait you need to implement:

```rust
pub trait Executor<EM, I, S, Z>: UsesState<State = S>
where
    EM: EventManager<State = S>,
    I: Input,
    S: State,
    Z: Fuzzer<EM, I, S>,
{
    fn run_target(
        &mut self,
        fuzzer: &mut Z,
        state: &mut S,
        mgr: &mut EM,
        input: &I,
    ) -> Result<ExitKind, Error>;

    // Optional hooks
    fn pre_exec(&mut self, _state: &mut S, _input: &I) -> Result<(), Error> {
        Ok(())
    }

    fn post_exec(&mut self, _state: &mut S, _input: &I) -> Result<(), Error> {
        Ok(())
    }
}
```

### Breaking Down the Signature

```rust
pub trait Executor<EM, I, S, Z>: UsesState<State = S>
//                ^^^^^^^^^^^^    ^^^^^^^^^^^^^^^^^^^^^^
//                4 generics      Must implement UsesState
where
    EM: EventManager<State = S>,  // Event manager must match state
    I: Input,                      // Input must be valid input type
    S: State,                      // State must be valid state type
    Z: Fuzzer<EM, I, S>,          // Fuzzer must coordinate these types
```

**Translation**: "An Executor works with specific types for event management, input, state, and fuzzer. It must declare what State it uses, and all types must be compatible."

### The UsesState Marker Trait

```rust
pub trait UsesState {
    type State: State;
}
```

This is a **marker trait** that associates your executor with a state type.

**Why?**: So other code can ask "what State does this Executor use?" without needing all four generic parameters.

## Example 1: A Simple Custom Executor

Let's build a `LoggingExecutor` that logs every execution:

```rust
use libafl::{
    executors::{Executor, ExitKind},
    inputs::Input,
    state::{State, UsesState},
    Error,
};
use std::marker::PhantomData;

/// Custom executor that logs every execution
pub struct LoggingExecutor<H, I, S>
where
    H: FnMut(&I) -> ExitKind,
    I: Input,
    S: State,
{
    harness: H,
    exec_count: usize,
    phantom: PhantomData<(I, S)>,
}

impl<H, I, S> LoggingExecutor<H, I, S>
where
    H: FnMut(&I) -> ExitKind,
    I: Input,
    S: State,
{
    pub fn new(harness: H) -> Self {
        println!("🔧 LoggingExecutor created");
        Self {
            harness,
            exec_count: 0,
            phantom: PhantomData,
        }
    }
}

// Step 1: Implement UsesState marker trait
impl<H, I, S> UsesState for LoggingExecutor<H, I, S>
where
    H: FnMut(&I) -> ExitKind,
    I: Input,
    S: State,
{
    type State = S;
    //           ^
    //           Associate our executor with state type S
}

// Step 2: Implement the Executor trait
impl<EM, H, I, S, Z> Executor<EM, I, S, Z> for LoggingExecutor<H, I, S>
where
    EM: EventManager<State = S>,
    H: FnMut(&I) -> ExitKind,
    I: Input,
    S: State,
    Z: Fuzzer<EM, I, S>,
{
    fn run_target(
        &mut self,
        _fuzzer: &mut Z,
        _state: &mut S,
        _mgr: &mut EM,
        input: &I,
    ) -> Result<ExitKind, Error> {
        self.exec_count += 1;

        println!("📝 Execution #{}: Running target...", self.exec_count);

        let exit_kind = (self.harness)(input);

        println!("   Result: {:?}", exit_kind);

        Ok(exit_kind)
    }
}
```

### Type Analysis

Let's trace the generics:

```rust
pub struct LoggingExecutor<H, I, S>
//                         ^^^^^^^
//                         3 type parameters
where
    H: FnMut(&I) -> ExitKind,  // Harness function type
    I: Input,                   // Input type
    S: State,                   // State type
```

**Why these generics?**
- `H`: We need to store the harness function (different types for different closures)
- `I`: We need to know input type (required by `Input`)
- `S`: We need to know state type (required by `UsesState`)

**Why PhantomData?**
```rust
phantom: PhantomData<(I, S)>,
```

We declare `I` and `S` as type parameters, but don't actually store them. `PhantomData` tells the compiler "yes, we're using these types" so it doesn't complain.

---

### Type Analysis: The Executor Implementation

```rust
impl<EM, H, I, S, Z> Executor<EM, I, S, Z> for LoggingExecutor<H, I, S>
//   ^^^^^^^^^^^^^^^                           ^^^^^^^^^^^^^^^^^^^^^^^^^
//   5 type params for impl                    Our struct with 3 params
```

**Why 5 type parameters in `impl`?**

- `H`, `I`, `S`: From our struct definition
- `EM`, `Z`: Required by the `Executor` trait (event manager and fuzzer)

**The struct only has 3, but the trait needs 5!**

---

## Example 2: Executor with Observers

Now let's build an executor that manages observers (like `InProcessExecutor`):

```rust
use libafl::{
    executors::{Executor, ExitKind, HasObservers},
    observers::ObserversTuple,
    inputs::Input,
    state::{State, UsesState},
    Error,
};

pub struct CustomExecutor<H, OT, I, S>
where
    H: FnMut(&I) -> ExitKind,
    OT: ObserversTuple<I, S>,
    I: Input,
    S: State,
{
    harness: H,
    observers: OT,
    phantom: PhantomData<(I, S)>,
}

impl<H, OT, I, S> CustomExecutor<H, OT, I, S>
where
    H: FnMut(&I) -> ExitKind,
    OT: ObserversTuple<I, S>,
    I: Input,
    S: State,
{
    pub fn new(harness: H, observers: OT) -> Self {
        Self {
            harness,
            observers,
            phantom: PhantomData,
        }
    }
}

// Implement UsesState
impl<H, OT, I, S> UsesState for CustomExecutor<H, OT, I, S>
where
    H: FnMut(&I) -> ExitKind,
    OT: ObserversTuple<I, S>,
    I: Input,
    S: State,
{
    type State = S;
}

// Implement HasObservers (allows access to observers)
impl<H, OT, I, S> HasObservers for CustomExecutor<H, OT, I, S>
where
    H: FnMut(&I) -> ExitKind,
    OT: ObserversTuple<I, S>,
    I: Input,
    S: State,
{
    type Observers = OT;

    fn observers(&self) -> &Self::Observers {
        &self.observers
    }

    fn observers_mut(&mut self) -> &mut Self::Observers {
        &mut self.observers
    }
}

// Implement Executor
impl<EM, H, OT, I, S, Z> Executor<EM, I, S, Z> for CustomExecutor<H, OT, I, S>
where
    EM: EventManager<State = S>,
    H: FnMut(&I) -> ExitKind,
    OT: ObserversTuple<I, S>,
    I: Input,
    S: State,
    Z: Fuzzer<EM, I, S>,
{
    fn run_target(
        &mut self,
        _fuzzer: &mut Z,
        state: &mut S,
        _mgr: &mut EM,
        input: &I,
    ) -> Result<ExitKind, Error> {
        // Call pre_exec on all observers
        self.observers.pre_exec_all(state, input)?;

        // Run the harness
        let exit_kind = (self.harness)(input);

        // Call post_exec on all observers
        self.observers.post_exec_all(state, input, &exit_kind)?;

        Ok(exit_kind)
    }
}
```

### Type Analysis

Now we have **4 type parameters** on the struct:

```rust
pub struct CustomExecutor<H, OT, I, S>
//                        ^^^^^^^^^^^
//                        4 type parameters
where
    H: FnMut(&I) -> ExitKind,
    OT: ObserversTuple<I, S>,  // ← New: observers tuple
    I: Input,
    S: State,
```

And **5 type parameters** on the `Executor` impl:

```rust
impl<EM, H, OT, I, S, Z> Executor<EM, I, S, Z> for CustomExecutor<H, OT, I, S>
//   ^^^^^^^^^^^^^^^^^^                             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
//   5 params for trait                             4 params for struct
```

**The pattern**: Struct defines its own types, trait implementation adds the coordination types (`EM`, `Z`).

---

## Example 3: Network Executor (Most Complex)

Let's build a realistic executor that sends inputs over TCP:

```rust
use std::net::TcpStream;
use std::io::Write;
use std::time::Duration;

pub struct NetworkExecutor<I, S>
where
    I: Input + HasTargetBytes,
    S: State,
{
    target_addr: String,
    timeout: Duration,
    phantom: PhantomData<(I, S)>,
}

impl<I, S> NetworkExecutor<I, S>
where
    I: Input + HasTargetBytes,
    S: State,
{
    pub fn new(target_addr: String, timeout: Duration) -> Self {
        Self {
            target_addr,
            timeout,
            phantom: PhantomData,
        }
    }

    fn send_input(&mut self, input: &I) -> Result<ExitKind, Error> {
        // Connect to target
        let mut stream = TcpStream::connect(&self.target_addr)
            .map_err(|e| Error::unknown(format!("Connection failed: {}", e)))?;

        stream.set_write_timeout(Some(self.timeout))
            .map_err(|e| Error::unknown(format!("Set timeout failed: {}", e)))?;

        // Send input
        let bytes = input.target_bytes();
        stream.write_all(bytes.as_slice())
            .map_err(|e| Error::unknown(format!("Write failed: {}", e)))?;

        // For simplicity, assume success (in reality, check response)
        Ok(ExitKind::Ok)
    }
}

impl<I, S> UsesState for NetworkExecutor<I, S>
where
    I: Input + HasTargetBytes,
    S: State,
{
    type State = S;
}

impl<EM, I, S, Z> Executor<EM, I, S, Z> for NetworkExecutor<I, S>
where
    EM: EventManager<State = S>,
    I: Input + HasTargetBytes,
    S: State,
    Z: Fuzzer<EM, I, S>,
{
    fn run_target(
        &mut self,
        _fuzzer: &mut Z,
        _state: &mut S,
        _mgr: &mut EM,
        input: &I,
    ) -> Result<ExitKind, Error> {
        self.send_input(input)
    }
}
```

### Key Points

1. **Fewer generics**: Only `I` and `S` — no harness function, no observers
2. **HasTargetBytes bound**: `I: Input + HasTargetBytes` to get bytes from input
3. **Error handling**: Use `Error::unknown()` to wrap errors
4. **Simplification**: Real version would detect crashes/timeouts from target

---

## Common Errors and Solutions

### Error 1: "associated type `State` not found for `MyExecutor`"

```rust
error[E0220]: associated type `State` not found for `MyExecutor<...>`
```

**Problem**: You forgot to implement `UsesState`

**Solution**:
```rust
impl<I, S> UsesState for MyExecutor<I, S>
where
    I: Input,
    S: State,
{
    type State = S;  // ← Add this!
}
```

---

### Error 2: "trait bound not satisfied: `MyExecutor: Executor`"

```rust
error[E0277]: the trait bound `MyExecutor<...>: Executor<...>` is not satisfied
```

**Problem**: Missing trait bounds in your struct or impl

**Solution**: Check that all generics have the right bounds:

```rust
// BAD
pub struct MyExecutor<H, I, S> {
    //  No bounds!
}

// GOOD
pub struct MyExecutor<H, I, S>
where
    H: FnMut(&I) -> ExitKind,
    I: Input,
    S: State,
{
    // ...
}
```

---

### Error 3: "expected 4 type parameters, found 3"

```rust
error[E0107]: struct takes 4 generic arguments but 3 were supplied
```

**Problem**: You added a generic to your struct but didn't update usages

**Solution**: Update all usages:

```rust
// If you change this:
pub struct MyExecutor<H, OT, I, S> { ... }
//                    ^^^^^^^^^^^^ 4 params

// Update this:
impl<...> UsesState for MyExecutor<H, OT, I, S> { ... }
//                                  ^^^^^^^^^^^^ Match!
```

---

### Error 4: "PhantomData unused"

```rust
warning: field `phantom` is never read
```

**Problem**: You declared `PhantomData` but didn't initialize it

**Solution**:
```rust
impl<H, I, S> MyExecutor<H, I, S> {
    pub fn new(harness: H) -> Self {
        Self {
            harness,
            phantom: PhantomData,  // ← Initialize!
        }
    }
}
```

---

## Exercise 1: Add Timeout Detection

Modify `NetworkExecutor` to detect timeouts:

```rust
use std::time::Instant;

impl<EM, I, S, Z> Executor<EM, I, S, Z> for NetworkExecutor<I, S>
where
    EM: EventManager<State = S>,
    I: Input + HasTargetBytes,
    S: State,
    Z: Fuzzer<EM, I, S>,
{
    fn run_target(
        &mut self,
        _fuzzer: &mut Z,
        _state: &mut S,
        _mgr: &mut EM,
        input: &I,
    ) -> Result<ExitKind, Error> {
        let start = Instant::now();

        // TODO: Implement timeout detection
        // Hint: Check if elapsed time > self.timeout

        let result = self.send_input(input)?;

        // TODO: Return ExitKind::Timeout if took too long

        Ok(result)
    }
}
```

<details>
<summary>Solution</summary>

```rust
fn run_target(
    &mut self,
    _fuzzer: &mut Z,
    _state: &mut S,
    _mgr: &mut EM,
    input: &I,
) -> Result<ExitKind, Error> {
    let start = Instant::now();

    let result = self.send_input(input)?;

    let elapsed = start.elapsed();

    if elapsed > self.timeout {
        Ok(ExitKind::Timeout)
    } else {
        Ok(result)
    }
}
```

</details>

---

## Exercise 2: Add Pre/Post Hooks

Add custom pre_exec and post_exec hooks to `LoggingExecutor`:

```rust
impl<EM, H, I, S, Z> Executor<EM, I, S, Z> for LoggingExecutor<H, I, S>
where
    EM: EventManager<State = S>,
    H: FnMut(&I) -> ExitKind,
    I: Input + HasTargetBytes,
    S: State,
    Z: Fuzzer<EM, I, S>,
{
    fn pre_exec(&mut self, _state: &mut S, input: &I) -> Result<(), Error> {
        // TODO: Log input size before execution
        println!("⏱️  About to execute input of size: ???");
        Ok(())
    }

    fn run_target(
        &mut self,
        _fuzzer: &mut Z,
        _state: &mut S,
        _mgr: &mut EM,
        input: &I,
    ) -> Result<ExitKind, Error> {
        let exit_kind = (self.harness)(input);
        Ok(exit_kind)
    }

    fn post_exec(&mut self, _state: &mut S, _input: &I) -> Result<(), Error> {
        // TODO: Log total executions after execution
        println!("✅ Total executions: ???");
        Ok(())
    }
}
```

<details>
<summary>Solution</summary>

```rust
fn pre_exec(&mut self, _state: &mut S, input: &I) -> Result<(), Error> {
    let size = input.target_bytes().as_slice().len();
    println!("⏱️  About to execute input of size: {}", size);
    Ok(())
}

fn post_exec(&mut self, _state: &mut S, _input: &I) -> Result<(), Error> {
    println!("✅ Total executions: {}", self.exec_count);
    Ok(())
}
```

**Note**: We need to add `HasTargetBytes` bound to `I` in the impl block:

```rust
impl<EM, H, I, S, Z> Executor<EM, I, S, Z> for LoggingExecutor<H, I, S>
where
    EM: EventManager<State = S>,
    H: FnMut(&I) -> ExitKind,
    I: Input + HasTargetBytes,  // ← Added bound
    S: State,
    Z: Fuzzer<EM, I, S>,
{
    // ...
}
```

</details>

---

## Exercise 3: Debug These Trait Bounds

What's wrong with this code?

```rust
pub struct BrokenExecutor<H, I> {
    harness: H,
    phantom: PhantomData<I>,
}

impl<I> UsesState for BrokenExecutor<H, I> {
    type State = I;  // ← Using Input as State!
}

impl<EM, H, I, Z> Executor<EM, I, I, Z> for BrokenExecutor<H, I>
where
    EM: EventManager,
    H: FnMut(&I) -> ExitKind,
{
    fn run_target(
        &mut self,
        _fuzzer: &mut Z,
        _state: &mut I,
        _mgr: &mut EM,
        input: &I,
    ) -> Result<ExitKind, Error> {
        Ok((self.harness)(input))
    }
}
```

<details>
<summary>Answer</summary>

**Problems**:

1. **Missing `H` in `UsesState` impl**: `impl<I>` should be `impl<H, I>`
2. **Using `I` as State**: `type State = I;` should use a separate state type
3. **Missing trait bounds**: `EM: EventManager` needs `EventManager<State = S>`, `Z` needs bounds
4. **Wrong Executor generic**: `Executor<EM, I, I, Z>` uses `I` twice (once for input, once for state)

**Fixed version**:

```rust
pub struct FixedExecutor<H, I, S> {  // Added S
    harness: H,
    phantom: PhantomData<(I, S)>,    // Added S
}

impl<H, I, S> UsesState for FixedExecutor<H, I, S>  // Added H and S
where
    H: FnMut(&I) -> ExitKind,
    I: Input,
    S: State,
{
    type State = S;  // Use proper state type
}

impl<EM, H, I, S, Z> Executor<EM, I, S, Z> for FixedExecutor<H, I, S>  // Changed I, I to I, S
where
    EM: EventManager<State = S>,  // Added State = S
    H: FnMut(&I) -> ExitKind,
    I: Input,                      // Added bound
    S: State,                      // Added bound
    Z: Fuzzer<EM, I, S>,          // Added bound
{
    fn run_target(
        &mut self,
        _fuzzer: &mut Z,
        _state: &mut S,            // Changed I to S
        _mgr: &mut EM,
        input: &I,
    ) -> Result<ExitKind, Error> {
        Ok((self.harness)(input))
    }
}
```

</details>

---

## Advanced Pattern: Executor with Lifetime Parameters

Sometimes your executor borrows data:

```rust
pub struct BorrowingExecutor<'a, H, I, S>
where
    H: FnMut(&I) -> ExitKind,
    I: Input,
    S: State,
{
    harness: H,
    shared_data: &'a mut Vec<u8>,  // Borrows something
    phantom: PhantomData<(I, S)>,
}

impl<'a, H, I, S> UsesState for BorrowingExecutor<'a, H, I, S>
where
    H: FnMut(&I) -> ExitKind,
    I: Input,
    S: State + 'a,  // ← S must live as long as 'a
{
    type State = S;
}

impl<'a, EM, H, I, S, Z> Executor<EM, I, S, Z> for BorrowingExecutor<'a, H, I, S>
where
    EM: EventManager<State = S>,
    H: FnMut(&I) -> ExitKind + 'a,  // ← H must live as long as 'a
    I: Input + 'a,
    S: State + 'a,
    Z: Fuzzer<EM, I, S>,
{
    fn run_target(
        &mut self,
        _fuzzer: &mut Z,
        _state: &mut S,
        _mgr: &mut EM,
        input: &I,
    ) -> Result<ExitKind, Error> {
        // Can use self.shared_data here
        self.shared_data.push(42);

        Ok((self.harness)(input))
    }
}
```

**Key points**:
- Add `'a` lifetime parameter to struct and impl blocks
- Add `'a` bound to all types that might reference borrowed data: `S: State + 'a`

---

## Key Takeaways

1. **Executors are the execution engine**: They run your target with an input

2. **UsesState is required**: Always implement this marker trait

3. **Generics cascade**: Struct has some generics, trait impl adds more

4. **PhantomData for unused types**: If you declare `I` and `S` but don't store them, use `PhantomData`

5. **Trait bounds everywhere**: Add bounds on struct, `UsesState` impl, and `Executor` impl

6. **Associated types connect pieces**: `EventManager<State = S>` ensures compatibility

7. **Lifetimes complicate things**: If you borrow, add lifetime parameters and bounds

## Debugging Checklist

When implementing a custom executor:

- [ ] Struct has all necessary type parameters
- [ ] Implemented `UsesState` marker trait
- [ ] All generic types have appropriate trait bounds
- [ ] `UsesState` impl has same generics as struct
- [ ] `Executor` impl includes `EM` and `Z` generics
- [ ] Used `PhantomData` for unused type parameters
- [ ] If borrowing, added lifetime parameters and bounds

## What's Next?

You now know how to build custom executors! But when things go wrong, you need debugging skills.

👉 **Continue to [Lab 5: Debugging Trait Bound Errors](../lab-05-debugging/README.md)**

In Lab 5, we'll cover systematic approaches to debugging the most common and most frustrating LibAFL errors.

---

## Additional Resources

- [LibAFL Executor Trait Docs](https://docs.rs/libafl/latest/libafl/executors/trait.Executor.html)
- [Rust PhantomData](https://doc.rust-lang.org/std/marker/struct.PhantomData.html)
- [Understanding Marker Traits](https://doc.rust-lang.org/rust-by-example/trait/marker.html)
- [Associated Types](https://doc.rust-lang.org/book/ch19-03-advanced-traits.html#specifying-placeholder-types-in-trait-definitions-with-associated-types)
