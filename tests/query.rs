#![cfg(not(target_family = "wasm"))]

use std::time::Duration;

use dioxus::prelude::*;
use dioxus_core::NoOpMutations;

use dioxus_query::query::{use_query, Query, QueryCapability};

const CLEAN_TIME: Duration = Duration::from_secs(5);
const INTERVAL: Duration = Duration::from_secs(1);

static ROWS: GlobalSignal<Vec<(u32, Option<Expected>)>> =
    Signal::global(|| vec![(1, None), (2, None)]);
static RUNS: GlobalSignal<u32> = Signal::global(|| 0);

#[derive(Clone, Copy, PartialEq)]
enum Expected {
    Pending,
    Settled,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct SharedQuery;

impl QueryCapability for SharedQuery {
    type Ok = ();
    type Err = ();
    type Keys = ();

    async fn run(&self, _: &()) -> Result<(), ()> {
        *RUNS.write() += 1;
        Ok(())
    }
}

#[component]
fn Row(interval: Duration, expected: Option<Expected>) -> Element {
    let query = use_query(
        Query::new((), SharedQuery)
            .stale_time(Duration::MAX)
            .clean_time(CLEAN_TIME)
            .interval_time(interval),
    );
    if let Some(expected) = expected {
        let reader = query.peek();
        match expected {
            Expected::Pending => assert!(reader.state().is_pending()),
            Expected::Settled => assert!(reader.state().is_ok()),
        }
    }
    rsx! { "row" }
}

#[component]
fn App(interval: Duration) -> Element {
    rsx! {
        for (id, expected) in ROWS() {
            Row { key: "{id}", interval, expected }
        }
    }
}

fn mount_app(interval: Duration) -> VirtualDom {
    let mut dom = VirtualDom::new_with_props(App, AppProps { interval });
    dom.rebuild_in_place();
    dom.render_immediate(&mut NoOpMutations);
    dom
}

fn set_rows(dom: &mut VirtualDom, rows: Vec<(u32, Option<Expected>)>) {
    dom.in_runtime(|| *ROWS.write() = rows);
    dom.render_immediate(&mut NoOpMutations);
}

async fn advance(dom: &mut VirtualDom, duration: Duration) {
    tokio::time::sleep(duration).await;
    dom.render_immediate(&mut NoOpMutations);
}

#[tokio::test(start_paused = true)]
async fn cache_outlives_non_reading_hooks_until_the_last_unmounts() {
    let mut dom = mount_app(Duration::MAX);
    set_rows(&mut dom, vec![(2, None)]);
    advance(&mut dom, CLEAN_TIME + INTERVAL).await;
    set_rows(&mut dom, vec![(2, Some(Expected::Settled))]);

    set_rows(&mut dom, vec![]);
    advance(&mut dom, CLEAN_TIME + INTERVAL).await;
    set_rows(&mut dom, vec![(3, Some(Expected::Pending))]);
}

#[tokio::test(start_paused = true)]
async fn polling_stops_only_when_the_last_hook_unmounts() {
    let mut dom = mount_app(INTERVAL);
    advance(&mut dom, INTERVAL * 2).await;
    let initial_runs = dom.in_runtime(|| *RUNS.peek());

    set_rows(&mut dom, vec![(2, None)]);
    advance(&mut dom, INTERVAL * 2).await;
    let runs = dom.in_runtime(|| *RUNS.peek());
    assert!(runs > initial_runs);

    set_rows(&mut dom, vec![]);
    advance(&mut dom, INTERVAL * 2).await;
    assert_eq!(dom.in_runtime(|| *RUNS.peek()), runs);
}
