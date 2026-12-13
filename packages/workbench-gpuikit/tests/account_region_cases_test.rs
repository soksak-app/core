//! The shared cases of the state of the region settings-accounts (`docs/spec/cases/account-region-state.json`, F2190): every workbench
//! gives the region the same state for the same accounts, declaration and draft.

use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    accounts::{Declared, NewFields, Provider},
    regions::{Regions, account_region_state, accounts_region},
};

/// cases reads the shared case file.
fn cases() -> Value {
    let path = format!(
        "{}/../../docs/spec/cases/account-region-state.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(&path).expect("the shared cases"))
        .expect("the JSON of the cases")
}

/// text is the text member key of value.
fn text(value: &Value, key: &str) -> String {
    value[key].as_str().expect("a text").to_string()
}

#[test]
fn each_account_region_case_gives_its_state_which_the_region_takes() {
    let file = cases();
    let zone = jiff::tz::TimeZone::get(&text(&file, "zone")).expect("the zone");
    let mut regions = Regions::default();
    for case in file["cases"].as_array().expect("the cases") {
        let (name, input) = (text(case, "name"), &case["input"]);
        let list = |key: &str| input[key].as_array().expect("a list").clone();
        let declared = Declared {
            kinds: list("kinds")
                .iter()
                .map(|kind| (text(kind, "value"), text(kind, "label")))
                .collect(),
            providers: list("providers")
                .iter()
                .map(|provider| Provider {
                    id: text(provider, "id"),
                    label: text(provider, "label"),
                    interface: text(provider, "interface"),
                    models: Vec::new(),
                })
                .collect(),
            programs: json!({}),
            status: String::new(),
            login: String::new(),
            logout: String::new(),
            format: 1,
        };
        let fields = NewFields {
            id: text(&input["draft"], "id"),
            kind: input["draft"]["kind"].as_str().map(str::to_string),
        };
        let plugin = text(input, "plugin");
        let state = account_region_state(&plugin, &list("accounts"), &declared, &fields, &zone);
        assert_eq!(state, case["state"], "{name}");
        let id = accounts_region(&plugin);
        assert_eq!(
            regions.give(&id, "settings-accounts", state),
            Ok(Vec::new()),
            "{name}: the region takes the state"
        );
        let tree = regions.surface_mut(&id).expect("the region").tree();
        assert!(!tree.is_empty(), "{name}: the region draws");
    }
}

#[test]
fn a_region_that_core_does_not_declare_is_refused() {
    assert_eq!(
        Regions::default().give("region:x", "x", json!({})),
        Err("region x is not declared".to_string())
    );
}
