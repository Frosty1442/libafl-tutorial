// Basic LibAFL Fuzzer Template
// Copy this to start your own fuzzer!

use libafl::{
    corpus::{InMemoryCorpus, OnDiskCorpus},
    events::SimpleEventManager,
    executors::{inprocess::InProcessExecutor, ExitKind},
    feedbacks::{CrashFeedback, MaxMapFeedback},
    fuzzer::{Fuzzer, StdFuzzer},
    generators::RandBytesGenerator,
    inputs::{BytesInput, HasTargetBytes},
    monitors::SimpleMonitor,
    mutators::{havoc_mutations::havoc_mutations, scheduled::HavocScheduledMutator},
    observers::StdMapObserver,
    schedulers::QueueScheduler,
    stages::mutational::StdMutationalStage,
    state::StdState,
    Error,
};
use libafl_bolts::{current_nanos, nonzero, rands::StdRand, tuples::tuple_list, AsSlice};

// ==============================================================================
// STEP 1: Define your target function
// ==============================================================================

/// This is the function you want to fuzz - replace with your own!
fn target_function(data: &[u8]) -> Result<(), ()> {
    // Example: Simple parser with a bug
    if data.len() > 4 && &data[0..4] == b"FUZZ" {
        if data.len() > 100 {
            panic!("Bug found: buffer overflow!");
        }
    }
    Ok(())
}

// ==============================================================================
// STEP 2: Set up coverage tracking
// ==============================================================================

/// Coverage map - tracks which code paths we've executed
/// Adjust size based on your target complexity
const MAP_SIZE: usize = 65536;
static mut COVERAGE_MAP: [u8; MAP_SIZE] = [0; MAP_SIZE];

// ==============================================================================
// STEP 3: Create the harness
// ==============================================================================

/// The harness wraps your target function and handles coverage
fn harness(input: &BytesInput) -> ExitKind {
    // Fix lifetime issue - store target_bytes result
    let target_bytes = input.target_bytes();
    let bytes = target_bytes.as_slice();

    // Simple coverage simulation (replace with real instrumentation)
    unsafe {
        if !bytes.is_empty() {
            COVERAGE_MAP[0] = bytes[0];
        }
        if bytes.len() > 1 {
            COVERAGE_MAP[1] = bytes[1];
        }
    }

    // Run the target
    match target_function(bytes) {
        Ok(_) => ExitKind::Ok,
        Err(_) => ExitKind::Crash,
    }
}

// ==============================================================================
// STEP 4: Main fuzzer setup
// ==============================================================================

fn main() -> Result<(), Error> {
    println!("🚀 Starting LibAFL fuzzer");

    // Create observer (watches coverage map)
    #[allow(static_mut_refs)]  // Needed for coverage map access
    let observer = unsafe { StdMapObserver::new("coverage", &mut COVERAGE_MAP) };

    // Create feedback (decides if input is interesting)
    let mut feedback = MaxMapFeedback::new(&observer);
    let mut objective = CrashFeedback::new();

    // Create state (fuzzer's memory)
    let mut state = StdState::new(
        StdRand::with_seed(current_nanos()),
        InMemoryCorpus::new(),
        OnDiskCorpus::new("./crashes")?,
        &mut feedback,
        &mut objective,
    )?;

    // Create monitor (displays stats)
    let monitor = SimpleMonitor::new(|status| {
        println!("{}", status);
    });

    // Create event manager (for multi-core coordination)
    let mut event_manager = SimpleEventManager::new(monitor);

    // Create scheduler (picks inputs from corpus)
    let scheduler = QueueScheduler::new();

    // Create fuzzer (orchestrates everything)
    let mut fuzzer = StdFuzzer::new(scheduler, feedback, objective);

    // Create a mutable closure wrapping the harness
    let mut harness_fn = |input: &BytesInput| harness(input);

    // Create executor (runs the harness)
    let mut executor = InProcessExecutor::new(
        &mut harness_fn,
        tuple_list!(observer),
        &mut fuzzer,
        &mut state,
        &mut event_manager,
    )?;

    // Generate initial inputs
    let mut generator = RandBytesGenerator::new(nonzero!(32));
    state.generate_initial_inputs(
        &mut fuzzer,
        &mut executor,
        &mut generator,
        &mut event_manager,
        4,
    )?;

    // Create mutation stage
    let mutator = HavocScheduledMutator::new(havoc_mutations());
    let mut stages = tuple_list!(StdMutationalStage::new(mutator));

    println!("✅ Fuzzer initialized!");
    println!("🔍 Fuzzing... (Press Ctrl+C to stop)");
    println!("📁 Crashes will be saved to ./crashes/");

    // Run the fuzzing loop!
    fuzzer.fuzz_loop(&mut stages, &mut executor, &mut state, &mut event_manager)?;

    Ok(())
}
