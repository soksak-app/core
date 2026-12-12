//! The shared layer status cases verify the F1983 folding contract.
use serde::Deserialize;
use soksak_workbench_gpuikit::layer_status::{FoldableLayer, fold_layers};

#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    layers: Vec<FoldableLayer>,
    returns: Returns,
}

#[derive(Deserialize)]
struct Returns {
    layers: Vec<String>,
    rooms: Vec<Room>,
}

#[derive(Debug, Deserialize, PartialEq)]
struct Room {
    room: Option<String>,
    tabs: Vec<String>,
}

#[test]
fn every_shared_case_folds_the_status_layers() {
    let path = format!("{}/../../docs/spec/cases/layer-status.json", env!("CARGO_MANIFEST_DIR"));
    let file: Cases = serde_json::from_str(&std::fs::read_to_string(path).expect("layer status cases"))
        .expect("valid layer status cases");
    for case in file.cases {
        let folded = fold_layers(&case.layers);
        let layers: Vec<_> = folded.layers.into_iter().map(|layer| layer.tab).collect();
        let rooms: Vec<_> = folded.rooms.into_iter().map(|room| Room {
            room: room.room,
            tabs: room.layers.into_iter().map(|layer| layer.tab).collect(),
        }).collect();
        assert_eq!(layers, case.returns.layers, "{}", case.name);
        assert_eq!(rooms, case.returns.rooms, "{}", case.name);
    }
}
