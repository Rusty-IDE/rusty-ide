use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

use async_trait::async_trait;

use crate::{
    startup::{Progress, Startup, State, Step},
    Threads,
};

/// Does what its name says, and counts how often it ran.
struct MadeUp(&'static str, Arc<AtomicUsize>);

#[async_trait]
impl Step for MadeUp {
    fn name(&self) -> &'static str {
        self.0
    }

    fn limit(&self) -> Duration {
        Duration::from_millis(200)
    }

    async fn run(&self) -> Result<(), String> {
        let times_before = self.1.fetch_add(1, Ordering::SeqCst);
        match self.0 {
            "hangs" => std::future::pending().await,
            "breaks" => panic!("a bug"),
            "works later" if times_before == 0 => Err("not yet".into()),
            _ => Ok(()),
        }
    }
}

async fn all_ended(startup: &Startup) -> Vec<State> {
    let mut progress = startup.progress();
    let ended = |all: &Vec<Progress>| {
        all.iter()
            .all(|one| !matches!(one.state, State::Waiting | State::Working))
    };
    let all = tokio::time::timeout(Duration::from_secs(10), progress.wait_for(ended));
    let all = all.await.unwrap().unwrap();
    all.iter().map(|one| one.state.clone()).collect()
}

#[tokio::test]
async fn no_step_holds_up_another_and_only_what_failed_runs_again() {
    let names = ["hangs", "breaks", "works later", "works"];
    let runs = names.map(|_| Arc::new(AtomicUsize::new(0)));
    let steps = names.iter().zip(&runs);
    let steps = steps.map(|(name, runs)| Arc::new(MadeUp(name, runs.clone())) as Arc<dyn Step>);
    let startup = Startup::new(steps.collect(), Threads::current());
    assert!(runs.iter().all(|runs| runs.load(Ordering::SeqCst) == 0));

    startup.run();
    let states = all_ended(&startup).await;
    assert!(matches!(&states[0], State::Failed(why) if why.contains("no answer")));
    assert!(matches!(&states[1], State::Failed(why) if why.contains("mistake in Rusty")));
    assert_eq!(states[2..], [State::Failed("not yet".into()), State::Done]);

    startup.run();
    assert_eq!(all_ended(&startup).await[2..], [State::Done, State::Done]);
    let runs = runs.map(|runs| runs.load(Ordering::SeqCst));
    assert_eq!(runs, [2, 2, 2, 1]);
}
