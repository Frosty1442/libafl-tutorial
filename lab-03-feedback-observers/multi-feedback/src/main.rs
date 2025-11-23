use libafl::{
    corpus::{InMemoryCorpus, OnDiskCorpus},
    events::SimpleEventManager,
    executors::{inprocess::InProcessExecutor, ExitKind},
    feedbacks::{CrashFeedback, MaxMapFeedback},
    fuzzer::{Fuzzer, StdFuzzer},
    inputs::{BytesInput, HasTargetBytes},
    monitors::SimpleMonitor,
    mutators::{havoc_mutations::havoc_mutations, scheduled::HavocScheduledMutator},
    observers::{StdMapObserver, TimeObserver},
    schedulers::QueueScheduler,
    stages::mutational::StdMutationalStage,
    state::StdState,
    Evaluator,
    Error,
};
use libafl_bolts::{current_nanos, nonzero, rands::StdRand, tuples::tuple_list, AsSlice};

fn parse_input(data: &[u8]) -> Result<(), ()> {
    if data.len() > 4 && &data[0..4] == b"FUZZ" {
        if data.len() > 100 {
            panic!("Buffer overflow!");
        }
    }
    Ok(())
}

static mut COVERAGE_MAP: [u8; 16] = [0; 16];

fn harness(input: &BytesInput) -> ExitKind {
    let target_bytes = input.target_bytes();
    let bytes = target_bytes.as_slice();

    unsafe {
        COVERAGE_MAP[0] = bytes.first().copied().unwrap_or(0);
        if bytes.len() > 1 {
            COVERAGE_MAP[1] = bytes[1];
        }
    }

    match parse_input(bytes) {
        Ok(_) => ExitKind::Ok,
        Err(_) => ExitKind::Crash,
    }
}

fn main() -> Result<(), Error> {
    println!("🚀 Multi-Feedback Fuzzer Example");

    // Create observers
    #[allow(static_mut_refs)]
    let map_observer = unsafe {
        StdMapObserver::new("coverage", &mut COVERAGE_MAP)
    };
    let time_observer = TimeObserver::new("time");

    // Create feedback that references the map observer
    let mut feedback = MaxMapFeedback::new(&map_observer);

    // NOW tuple BOTH observers for the executor
    // This demonstrates using multiple observers even though only one feeds back
    let observers = tuple_list!(map_observer, time_observer);

    // Create objective (crash detection)
    let mut objective = CrashFeedback::new();

    // Create state
    let mut state = StdState::new(
        StdRand::with_seed(current_nanos()),
        InMemoryCorpus::new(),
        OnDiskCorpus::new("./crashes")?,
        &mut feedback,
        &mut objective,
    )?;

    let monitor = SimpleMonitor::new(|s| println!("{}", s));
    let mut event_manager = SimpleEventManager::new(monitor);

    let scheduler = QueueScheduler::new();
    let mut fuzzer = StdFuzzer::new(scheduler, feedback, objective);

    let mut harness_fn = |input: &BytesInput| harness(input);
    let mut executor = InProcessExecutor::new(
        &mut harness_fn,
        observers,
        &mut fuzzer,
        &mut state,
        &mut event_manager,
    )?;

    let seed = BytesInput::new(b"SEED".to_vec());
    fuzzer.add_input(&mut state, &mut executor, &mut event_manager, seed)?;

    let mutator = HavocScheduledMutator::new(havoc_mutations());
    let mut stages = tuple_list!(StdMutationalStage::new(mutator));

    println!("✅ Multi-feedback fuzzer initialized!");
    fuzzer.fuzz_loop(&mut stages, &mut executor, &mut state, &mut event_manager)?;

    Ok(())
}
