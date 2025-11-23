use libafl::{
    corpus::{InMemoryCorpus, OnDiskCorpus},
    events::{EventManager, SimpleEventManager},
    executors::{Executor, ExitKind},
    feedbacks::{CrashFeedback, MaxMapFeedback},
    fuzzer::{Fuzzer, StdFuzzer},
    inputs::{BytesInput, HasTargetBytes},
    monitors::SimpleMonitor,
    mutators::scheduled::{havoc_mutations, StdScheduledMutator},
    observers::StdMapObserver,
    schedulers::QueueScheduler,
    stages::mutational::StdMutationalStage,
    state::{State, StdState, UsesState},
    Evaluator,
    Error,
};
use libafl_bolts::{current_nanos, rands::StdRand, tuples::tuple_list, AsSlice};
use std::marker::PhantomData;

// Custom LoggingExecutor from Lab 4
pub struct LoggingExecutor<H, I, S>
where
    H: FnMut(&I) -> ExitKind,
    I: HasTargetBytes,
    S: State,
{
    harness: H,
    exec_count: usize,
    phantom: PhantomData<(I, S)>,
}

impl<H, I, S> LoggingExecutor<H, I, S>
where
    H: FnMut(&I) -> ExitKind,
    I: HasTargetBytes,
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

impl<H, I, S> UsesState for LoggingExecutor<H, I, S>
where
    H: FnMut(&I) -> ExitKind,
    I: HasTargetBytes,
    S: State,
{
    type State = S;
}

impl<EM, H, I, S, Z> Executor<EM, Z> for LoggingExecutor<H, I, S>
where
    EM: EventManager<I, S>,
    H: FnMut(&I) -> ExitKind,
    I: HasTargetBytes,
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

// Target function and harness
fn parse_input(data: &[u8]) -> Result<(), ()> {
    if data.len() > 4 && &data[0..4] == b"FUZZ" {
        if data.len() > 100 {
            panic!("Bug found!");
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
    }

    match parse_input(bytes) {
        Ok(_) => ExitKind::Ok,
        Err(_) => ExitKind::Crash,
    }
}

fn main() -> Result<(), Error> {
    println!("🚀 Custom LoggingExecutor Example");

    #[allow(static_mut_refs)]
    let observer = unsafe { StdMapObserver::new("coverage", &mut COVERAGE_MAP) };
    let mut feedback = MaxMapFeedback::new(&observer);
    let mut objective = CrashFeedback::new();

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

    // Use our custom LoggingExecutor!
    let mut executor = LoggingExecutor::new(harness);

    let seed = BytesInput::new(b"SEED".to_vec());
    fuzzer.add_input(&mut state, &mut executor, &mut event_manager, seed)?;

    let mutator = StdScheduledMutator::new(havoc_mutations());
    let mut stages = tuple_list!(StdMutationalStage::new(mutator));

    println!("✅ Custom executor initialized!");
    fuzzer.fuzz_loop(&mut stages, &mut executor, &mut state, &mut event_manager)?;

    Ok(())
}
