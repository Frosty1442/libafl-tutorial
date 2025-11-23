use std::ptr;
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
    Evaluator,
    Error,
};
use libafl_bolts::{
    current_nanos, rands::StdRand, tuples::tuple_list, AsSlice,
};

fn parse_input(data: &[u8]) -> Result<(), ()> {
    if data.len() > 4 && &data[0..4] == b"FUZZ" {
        if data.len() > 100 {
            panic!("Buffer overflow detected!");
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
        if bytes.len() > 4 {
            COVERAGE_MAP[2] = if &bytes[0..4] == b"FUZZ" { 1 } else { 0 };
        }
        if bytes.len() > 100 {
            COVERAGE_MAP[3] = 1;
        }
    }

    match parse_input(bytes) {
        Ok(_) => ExitKind::Ok,
        Err(_) => ExitKind::Crash,
    }
}

fn main() -> Result<(), Error> {
    println!("🚀 Starting simple LibAFL fuzzer");

    #[allow(static_mut_refs)]
    let observer = unsafe {
        StdMapObserver::new("coverage", &mut COVERAGE_MAP)
    };

    let mut feedback = MaxMapFeedback::new(&observer);
    let mut objective = CrashFeedback::new();

    let mut state = StdState::new(
        StdRand::with_seed(current_nanos()),
        InMemoryCorpus::new(),
        OnDiskCorpus::new("./crashes")?,
        &mut feedback,
        &mut objective,
    )?;

    let monitor = SimpleMonitor::new(|status| {
        println!("{}", status);
    });

    let mut event_manager = SimpleEventManager::new(monitor);
    let scheduler = QueueScheduler::new();
    let mut fuzzer = StdFuzzer::new(scheduler, feedback, objective);

    let mut harness_fn = |input: &BytesInput| harness(input);
    let mut executor = InProcessExecutor::new(
        &mut harness_fn,
        tuple_list!(observer),
        &mut fuzzer,
        &mut state,
        &mut event_manager,
    )?;

    let seed_input = BytesInput::new(b"SEED".to_vec());
    fuzzer.add_input(&mut state, &mut executor, &mut event_manager, seed_input)?;

    let mutator = HavocScheduledMutator::new(havoc_mutations());
    let mut stages = tuple_list!(StdMutationalStage::new(mutator));

    println!("✅ Fuzzer initialized successfully!");
    fuzzer.fuzz_loop(&mut stages, &mut executor, &mut state, &mut event_manager)?;

    Ok(())
}
