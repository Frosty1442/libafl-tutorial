# LibAFL Tutorial: Mastering Type Bounds and Building Fuzzers

> **A practical, multi-phase tutorial for conquering LibAFL's type system and building production-ready fuzzers**

## Why This Tutorial?

If you've ever looked at LibAFL code and seen something like:

```rust
impl<OT, S, EM, Z> Executor<EM, PacketInput, S, Z> for ExampleExecutor<OT, S>
where
    OT: ObserversTuple<PacketInput, S>,
    S: State + HasClientPerfMonitor,
    // ... 10 more trait bounds ...
```

...and thought "**What is this alphabet soup?!**" — this tutorial is for you.

LibAFL is incredibly powerful, but its generic type system can feel overwhelming. This tutorial takes you from "confused by trait bounds" to "confidently building custom fuzzers" through hands-on labs that focus on **understanding the types**, not just copying code.

## What You'll Learn

- **Decode the Type System**: Understand what `S`, `EM`, `Z`, `OT`, and friends actually represent
- **Debug Like a Pro**: Learn systematic approaches to fixing trait bound errors
- **Build Incrementally**: Start simple, add complexity step-by-step
- **Think in Types**: Develop intuition for how LibAFL's components fit together
- **Avoid Common Pitfalls**: Learn from typical mistakes and how to prevent them

## Tutorial Structure

This tutorial is organized into 6 progressive labs:

### 🎯 [Lab 1: Understanding LibAFL's Type System](./lab-01-type-system/README.md)
**Duration**: 30-45 minutes
**What You'll Learn**:
- The core types: `State`, `EventManager`, `Fuzzer`, `Executor`, `Observer`
- Why LibAFL uses so many generics
- Reading trait bounds without panic
- The "mental model" for understanding type relationships

**Start Here If**: You're new to LibAFL or confused by the type signatures

---

### 🔨 [Lab 2: Your First Simple Fuzzer](./lab-02-simple-fuzzer/README.md)
**Duration**: 45-60 minutes
**What You'll Build**: A working fuzzer with minimal type complexity
**Key Concepts**:
- Setting up a basic fuzzer structure
- Using provided types vs. custom types
- Making your first successful compilation
- Running your first fuzzing campaign

**Start Here If**: You want to see working code ASAP

---

### 📊 [Lab 3: Adding Feedback and Observers](./lab-03-feedback-observers/README.md)
**Duration**: 60-90 minutes
**What You'll Build**: A fuzzer with code coverage tracking
**Key Concepts**:
- Understanding `ObserversTuple` and `FeedbackTuple`
- How observers collect data during execution
- How feedback uses observer data to guide fuzzing
- Debugging "trait not satisfied" errors

**Start Here If**: You have a basic fuzzer and want to add observability

---

### ⚙️ [Lab 4: Custom Executors and Complex Type Bounds](./lab-04-custom-executor/README.md)
**Duration**: 90-120 minutes
**What You'll Build**: A custom executor with complex constraints
**Key Concepts**:
- Implementing the `Executor` trait from scratch
- Managing lifetime parameters
- Working with associated types
- Understanding `UsesInput`, `UsesState`, and other "marker traits"

**Start Here If**: You need custom execution logic (in-process, fork, network, etc.)

---

### 🐛 [Lab 5: Debugging Trait Bound Errors](./lab-05-debugging/README.md)
**Duration**: 60 minutes (reference guide)
**What You'll Learn**:
- Systematic debugging workflow for trait errors
- Reading Rust compiler error messages for generics
- Common error patterns and their solutions
- Using `cargo expand` and other debugging tools
- The "type detective" methodology

**Start Here If**: You're stuck on a compiler error

---

### 🚀 [Lab 6: Building a Real-World Fuzzer](./lab-06-real-world/README.md)
**Duration**: 2-3 hours
**What You'll Build**: A complete fuzzer for a real target
**Key Concepts**:
- Putting all the pieces together
- Performance optimization
- Multi-core fuzzing
- Crash analysis and reproduction
- Integration with AFL++

**Start Here If**: You're ready to build production fuzzers

---

## Prerequisites

- **Rust Knowledge**: Intermediate level (understand traits, generics, lifetimes)
- **Fuzzing Basics**: Know what fuzzing is and why it's useful
- **System**: Linux or macOS (some labs may work on Windows with WSL)

Don't worry if you're not a Rust expert — we'll explain the tricky parts!

## Code Testing Status

All code examples have been tested for compilation:

| Lab | Status | Notes |
|-----|--------|-------|
| **Templates** | ✅ **TESTED** | Basic fuzzer template compiles cleanly |
| **Lab 1** | ℹ️ **Conceptual** | Type system explanations, no executable code |
| **Lab 2** | ✅ **TESTED** | Simple fuzzer compiles and runs |
| **Lab 3** | ✅ **TESTED** | Multi-observer example compiles |
| **Lab 4** | ⚠️ **Partial** | Concepts accurate, custom executor examples need additional work |
| **Lab 5** | ℹ️ **Reference** | Debugging guide, conceptual examples |
| **Lab 6** | ⚠️ **Conceptual** | QEMU examples require qemu-system installation |

**Tested on**: LibAFL 0.15.4 (latest), Rust 1.x

## Setup

```bash
# Install Rust (if not already installed)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Clone this tutorial
git clone <your-repo-url>
cd libafl-tutorial

# Test the basic template
cd templates/basic-fuzzer
cargo build --release

# Test Lab 2
cd ../../lab-02-simple-fuzzer/simple-fuzzer
cargo build --release

# Test Lab 3
cd ../../lab-03-feedback-observers/multi-feedback
cargo build --release
```

## How to Use This Tutorial

### Learning Path 1: "I'm New to LibAFL"
1. Start with Lab 1 to understand the type system
2. Work through Labs 2-6 in order
3. Refer to Lab 5 whenever you hit compiler errors

### Learning Path 2: "I Need to Build Something Now"
1. Jump to Lab 2 to get code running quickly
2. Reference Lab 1 when type signatures confuse you
3. Use Lab 5 as your debugging companion
4. Skip to Lab 6 once you're comfortable

### Learning Path 3: "I'm Stuck on Trait Bounds"
1. Start with Lab 5 to debug your current error
2. Work through Lab 1 to build understanding
3. Find the relevant advanced lab (3, 4, or 6) for your use case

## The Philosophy

This tutorial is built on three principles:

1. **Types First**: Understanding the type system unlocks everything else
2. **Incremental Complexity**: Each lab adds one new concept
3. **Learn by Debugging**: Errors are learning opportunities, not roadblocks

## Common Questions

**Q: Do I need to do all the labs?**
No! Jump to what you need. Each lab is self-contained with clear prerequisites.

**Q: I'm getting a compiler error not covered in the labs. What do I do?**
Check Lab 5 first. If still stuck, the LibAFL Discord and GitHub issues are helpful.

**Q: How is this different from other LibAFL tutorials?**
Most tutorials show you "what to type." This tutorial teaches you "how to think" about LibAFL's types so you can solve your own problems.

**Q: Can I use this with LibAFL version X.Y.Z?**
This tutorial is written for LibAFL 0.11+. The core type system concepts are stable, but specific APIs may change.

## Resources

- [LibAFL Official Docs](https://docs.rs/libafl/)
- [LibAFL GitHub](https://github.com/AFLplusplus/LibAFL)
- [LibAFL Book](https://aflplus.plus/libafl-book/)
- [Atredis LibAFL Workshop](https://www.atredis.com/blog/2023/12/4/a-libafl-introductory-workshop)

## Contributing

Found a bug? Have a suggestion? PRs welcome!

## Let's Get Started! 🚀

Ready to conquer LibAFL's type system? Head to **[Lab 1: Understanding LibAFL's Type System](./lab-01-type-system/README.md)** to begin your journey!

---

*"The best way to learn LibAFL is not to fight the type system, but to understand it."*
