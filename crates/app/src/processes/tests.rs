use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

use async_trait::async_trait;

use super::{Process, Processes, Shown, SignsOfLife, State};
use crate::Threads;

/// Does what its name says, and counts how often it ran.
struct MadeUp(&'static str, Arc<AtomicUsize>);

#[async_trait]
impl Process for MadeUp {
    fn name(&self) -> &'static str {
        self.0
    }

    fn patience(&self) -> Option<Duration> {
        Some(Duration::from_millis(200))
    }

    async fn run(&self, signs: SignsOfLife) -> Result<(), String> {
        let times_before = self.1.fetch_add(1, Ordering::SeqCst);
        match self.0 {
            "hangs" => std::future::pending().await,
            "breaks" => panic!("a bug"),
            "works later" if times_before == 0 => Err("not yet".into()),
            "takes long" => {
                for part in 1..=5 {
                    tokio::time::sleep(Duration::from_millis(80)).await;
                    signs.tell(format!("{part} of 5"));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

fn made_up(name: &'static str) -> (Arc<MadeUp>, Arc<AtomicUsize>) {
    let runs = Arc::new(AtomicUsize::new(0));
    (Arc::new(MadeUp(name, runs.clone())), runs)
}

async fn all_ended(processes: &Processes) -> Vec<Shown> {
    let mut shown = processes.shown();
    let ended = |all: &Vec<Shown>| all.iter().all(|one| one.state != State::Working);
    let all = tokio::time::timeout(Duration::from_secs(10), shown.wait_for(ended));
    let all = all.await.unwrap().unwrap();
    all.clone()
}

#[tokio::test]
async fn no_process_holds_up_another_and_one_can_run_again() {
    let processes = Processes::new(Threads::current());
    let names = ["hangs", "breaks", "works later", "works"];
    let made_up = names.map(made_up);
    for (process, _) in &made_up {
        processes.start(process.clone());
    }
    let ended = all_ended(&processes).await;
    assert!(matches!(&ended[0].state, State::Failed(why) if why.contains("no answer")));
    assert!(matches!(&ended[1].state, State::Failed(why) if why.contains("mistake in Rusty")));
    assert_eq!(ended[2].state, State::Failed("not yet".into()));
    assert_eq!(ended[3].state, State::Done);

    processes.again("works later");
    assert_eq!(all_ended(&processes).await[2].state, State::Done);
    let runs = made_up.map(|(_, runs)| runs.load(Ordering::SeqCst));
    assert_eq!(runs, [1, 1, 2, 1]);
}

#[tokio::test]
async fn a_process_may_take_long_while_it_gives_signs_of_life() {
    let processes = Processes::new(Threads::current());
    processes.start(made_up("takes long").0);
    let ended = all_ended(&processes).await;
    assert_eq!(ended[0].state, State::Done);
    assert_eq!(ended[0].how_far, "5 of 5");
}

/// Is dropped with the work.
struct Alive(Arc<AtomicUsize>);

impl Drop for Alive {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

struct Endless(Arc<AtomicUsize>);

#[async_trait]
impl Process for Endless {
    fn name(&self) -> &'static str {
        "endless"
    }

    fn patience(&self) -> Option<Duration> {
        Some(Duration::from_secs(60))
    }

    async fn run(&self, _: SignsOfLife) -> Result<(), String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        let _alive = Alive(self.0.clone());
        std::future::pending().await
    }
}

async fn wait_until(count: &AtomicUsize, wanted: usize) {
    let reached = async {
        while count.load(Ordering::SeqCst) != wanted {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let reached = tokio::time::timeout(Duration::from_secs(10), reached);
    reached.await.unwrap();
}

#[tokio::test]
async fn stopping_and_replacing_a_process_ends_its_work() {
    let processes = Processes::new(Threads::current());
    let (first, second) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    processes.start(Arc::new(Endless(first.clone())));
    wait_until(&first, 1).await;

    processes.start(Arc::new(Endless(second.clone())));
    wait_until(&first, 0).await;
    wait_until(&second, 1).await;
    let states = |all: &Vec<Shown>| all.iter().map(|one| one.state.clone()).collect::<Vec<_>>();
    assert_eq!(states(&processes.shown().borrow()), [State::Working]);

    processes.stop("endless");
    wait_until(&second, 0).await;
    assert_eq!(states(&processes.shown().borrow()), [State::Stopped]);
}

/// Tells when its work is dropped.
struct Holds(Arc<()>);

#[async_trait]
impl Process for Holds {
    fn name(&self) -> &'static str {
        "holds"
    }

    fn patience(&self) -> Option<Duration> {
        Some(Duration::from_secs(60))
    }

    async fn run(&self, signs: SignsOfLife) -> Result<(), String> {
        let _held = self.0.clone();
        signs.tell("holds it");
        std::future::pending().await
    }
}

#[tokio::test]
async fn nothing_works_any_more_after_the_end() {
    let processes = Processes::new(Threads::current());
    let held = Arc::new(());
    processes.start(Arc::new(Holds(held.clone())));
    let mut shown = processes.shown();
    let works = shown.wait_for(|all| all[0].how_far == "holds it");
    drop(works.await.unwrap());
    assert_eq!(Arc::strong_count(&held), 3);
    let ended = tokio::time::timeout(Duration::from_secs(10), processes.end());
    ended.await.unwrap();
    assert_eq!(
        Arc::strong_count(&held),
        2,
        "only the process itself has it"
    );
}
