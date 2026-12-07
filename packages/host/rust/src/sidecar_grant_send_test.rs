//! A grant request sends the granted folder as root with the grant member to a sidecar that declares grant true, and records no
//! session, owner or root for its surface (docs/spec/sidecars.md#requests). The same cases run in the Go host.
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{TryRecvError, sync_channel};

use serde_json::value::RawValue;

use super::{Failure, LineWrite, Message, Outgoing, Owner, Process, SidecarDeclaration, Sidecars};

#[derive(Clone)]
struct GrantOwner;

impl Owner for GrantOwner {
    fn key(&self) -> String {
        "window-a".into()
    }

    fn root(&self) -> Result<String, String> {
        Ok("/project".into())
    }

    fn deliver(&self, _message: Message) {}

    fn deliver_failure(&self, _failure: Failure) {}
}

/// An owner that records the surface of each message that its window receives.
#[derive(Clone, Default)]
struct RecordingOwner(Arc<std::sync::Mutex<Vec<String>>>);

impl Owner for RecordingOwner {
    fn key(&self) -> String {
        "window-a".into()
    }

    fn root(&self) -> Result<String, String> {
        Ok("/project".into())
    }

    fn deliver(&self, message: Message) {
        self.0.lock().unwrap().push(message.surface);
    }

    fn deliver_failure(&self, _failure: Failure) {}
}

/// Returns the service of the name fixture-grant, declared with data, whose running process holds the receiver of its outbox.
fn grant_service<O: Owner>(
    data: &str,
) -> (
    Sidecars<O>,
    std::sync::mpsc::Receiver<Outgoing>,
    crate::test_folder::Folder,
) {
    let folder = crate::test_folder::Folder::new();
    let declaration = SidecarDeclaration {
        name: "fixture-grant".into(),
        folder: folder.path().to_path_buf(),
        data: data.as_bytes().to_vec(),
        error: None,
        version: "0.0.1".into(),
        dependents: Vec::new(),
    };
    let sidecars = Sidecars::<O>::new(&[declaration], folder.path().to_path_buf()).unwrap();
    let (sender, receiver) = sync_channel(4);
    {
        let mut state = sidecars.core.state.lock().unwrap();
        state.running.insert(
            "fixture-grant".into(),
            Process {
                child: None,
                exit: None,
                outbox: sender,
                writing: Arc::new(LineWrite::default()),
                persistent: None,
                plugins: Vec::new(),
                surfaces: HashSet::new(),
                roots: HashMap::new(),
                closed_surfaces: HashSet::new(),
                grant_surfaces: HashSet::new(),
                read_ended: None,
                terminated: Default::default(),
            },
        );
    }
    (sidecars, receiver, folder)
}

// contract: sidecars.requests.sends-grant-root
#[test]
fn grant_request_sends_the_folder_without_a_session() {
    let (sidecars, receiver, folder) = grant_service::<GrantOwner>(
        r#"{"executable":"grant","displayName":"soksak://sidecar/probe","protocol":1,"grant":true}"#,
    );
    let granted = folder.path().display().to_string();
    let body = RawValue::from_string(r#"{"operation":"list"}"#.into()).unwrap();
    sidecars
        .send_grant_at_root(&GrantOwner, "fixture-grant", "tab-1", &granted, &body, &[])
        .unwrap();
    let Outgoing::Line(line) = receiver.try_recv().unwrap() else {
        panic!("the grant request sent a non-line message")
    };
    let request: serde_json::Value = serde_json::from_slice(&line.bytes).unwrap();
    assert_eq!(request["surface"], "tab-1");
    assert_eq!(request["root"], granted.as_str());
    assert_eq!(request["grant"], true);
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
    let state = sidecars.core.state.lock().unwrap();
    assert!(
        !state.roots.contains_key("tab-1"),
        "a grant request recorded a root"
    );
    assert!(
        !state.owners.contains_key("tab-1"),
        "a grant request recorded an owner"
    );
    assert!(
        !state.running["fixture-grant"].surfaces.contains("tab-1"),
        "a grant request recorded its surface"
    );
}

// The reply of a grant request goes to the window of its surface, and the grant keeps no session: the reply is no protocol
// violation, and the close of the surface sends no closed message (docs/spec/sidecars.md).
// contract: sidecars.requests.sends-grant-root
#[test]
fn the_reply_of_a_grant_request_goes_to_the_window_of_its_surface() {
    let (sidecars, receiver, folder) = grant_service::<RecordingOwner>(
        r#"{"executable":"grant","displayName":"soksak://sidecar/probe","protocol":1,"grant":true}"#,
    );
    let owner = RecordingOwner::default();
    let granted = folder.path().display().to_string();
    let body = RawValue::from_string(r#"{"operation":"list"}"#.into()).unwrap();
    sidecars
        .send_grant_at_root(&owner, "fixture-grant", "tab-1", &granted, &body, &[])
        .unwrap();
    receiver.try_recv().unwrap();
    let (tx, _rx) = sync_channel(4);
    let mut reply: &[u8] = b"{\"surface\":\"tab-1\",\"body\":{\"entries\":[]}}\n";
    let violation = super::relay(
        &mut reply,
        &sidecars.core.state,
        "fixture-grant",
        0,
        None,
        &tx,
        &mut None,
    );
    assert_eq!(
        violation, None,
        "the reply of a grant request is a violation"
    );
    assert_eq!(*owner.0.lock().unwrap(), vec!["tab-1".to_string()]);
    sidecars.close_owned(&owner, &|_| true).unwrap();
    assert!(
        matches!(receiver.try_recv(), Err(TryRecvError::Empty)),
        "the close of a grant surface sent a message"
    );
}

// contract: sidecars.requests.refuses-grant-folder
#[test]
fn grant_request_to_an_undeclared_grant_sidecar_is_refused() {
    let (sidecars, _receiver, folder) = grant_service::<GrantOwner>(
        r#"{"executable":"grant","displayName":"soksak://sidecar/probe","protocol":1}"#,
    );
    let body = RawValue::from_string("{}".into()).unwrap();
    let error = sidecars
        .send_grant_at_root(
            &GrantOwner,
            "fixture-grant",
            "tab-1",
            &folder.path().display().to_string(),
            &body,
            &[],
        )
        .unwrap_err();
    assert_eq!(
        error,
        "sidecar fixture-grant: does not serve folder grant requests"
    );
}

/// An owner of a window that is named by its key, for a surface that another window owns.
#[derive(Clone)]
struct KeyedOwner(&'static str);

impl Owner for KeyedOwner {
    fn key(&self) -> String {
        self.0.into()
    }

    fn root(&self) -> Result<String, String> {
        Ok("/project".into())
    }

    fn deliver(&self, _message: Message) {}

    fn deliver_failure(&self, _failure: Failure) {}
}

// contract: sidecars.requests.refuses-grant-folder
#[test]
fn grant_request_for_a_surface_of_another_window_is_refused() {
    let folder = crate::test_folder::Folder::new();
    let declaration = SidecarDeclaration {
        name: "fixture-grant".into(),
        folder: folder.path().to_path_buf(),
        data: r#"{"executable":"grant","displayName":"soksak://sidecar/probe","protocol":1,"grant":true}"#
            .as_bytes()
            .to_vec(),
        error: None,
        version: "0.0.1".into(),
        dependents: Vec::new(),
    };
    let sidecars =
        Sidecars::<KeyedOwner>::new(&[declaration], folder.path().to_path_buf()).unwrap();
    let (sender, receiver) = sync_channel(4);
    {
        let mut state = sidecars.core.state.lock().unwrap();
        state.running.insert(
            "fixture-grant".into(),
            Process {
                child: None,
                exit: None,
                outbox: sender,
                writing: Arc::new(LineWrite::default()),
                persistent: None,
                plugins: Vec::new(),
                surfaces: HashSet::new(),
                roots: HashMap::new(),
                closed_surfaces: HashSet::new(),
                grant_surfaces: HashSet::new(),
                read_ended: None,
                terminated: Default::default(),
            },
        );
        state.owners.insert("tab-1".into(), KeyedOwner("window-b"));
    }
    let body = RawValue::from_string(r#"{"operation":"list"}"#.into()).unwrap();
    let error = sidecars
        .send_grant_at_root(
            &KeyedOwner("window-a"),
            "fixture-grant",
            "tab-1",
            &folder.path().display().to_string(),
            &body,
            &[],
        )
        .unwrap_err();
    assert_eq!(error, "surface tab-1 belongs to another window");
    assert!(
        matches!(receiver.try_recv(), Err(TryRecvError::Empty)),
        "a refused grant request reached the sidecar"
    );
}
