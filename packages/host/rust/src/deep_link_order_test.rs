//! The deep links that the framework delivers one after another reach the queue of the host in their order of arrival
//! (docs/spec/native-host.md#deep-links). The same case runs in the Go host.

use std::sync::{Arc, PoisonError, mpsc};

use crate::framework::AppHandle;
use crate::test_framework::Fixture;

use super::{open, queue};

// contract: deep-link.launch.links-run-in-arrival-order
#[test]
fn the_deep_links_of_the_framework_reach_the_queue_in_their_order_of_arrival() {
    let app = AppHandle::new(Arc::new(Fixture::default()));
    let links: Vec<String> = (0..64)
        .map(|index| format!("soksak://core/open?index={index}"))
        .collect();
    for (index, link) in links.iter().enumerate() {
        open(&app, link.clone());
        let held: Vec<String> = queue(&app)
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pending
            .iter()
            .cloned()
            .collect();
        assert_eq!(
            held,
            links[..=index],
            "the queue does not hold the delivered links in their order of arrival when open returns"
        );
    }
    let (sender, received) = mpsc::channel();
    queue(&app).ready(move |value: &str| {
        sender
            .send(value.to_string())
            .expect("the test receives the links");
    });
    for (index, want) in links.iter().enumerate() {
        assert_eq!(
            &received.recv().expect("the queue runs every link"),
            want,
            "link {index} of the queue"
        );
    }
}
