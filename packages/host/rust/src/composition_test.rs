//! Checks that the DOM overlays of a view surface keep their declared order, insets and visibility on their way to the native surface.

use std::collections::HashMap;

use super::{CompositionPlacement, dom_overlays};
use crate::platform::{DOMOverlay, Insets};

fn placement(name: &str, insets: [f64; 4], visible: bool) -> (String, CompositionPlacement) {
    let [left, top, right, bottom] = insets;
    (
        name.to_string(),
        CompositionPlacement {
            name: name.to_string(),
            left,
            top,
            right,
            bottom,
            visible,
        },
    )
}

// contract: view.overlays.reach-native-in-declared-order
#[test]
fn a_view_overlay_reaches_the_native_surface_in_its_declared_order() {
    // The overlays are declared as the toolbar then the sidebar, and the placements arrive in another order. The
    // native surface receives one entry per declared overlay with its own insets and visibility.
    let names = vec!["toolbar".to_string(), "sidebar".to_string()];
    let overlays: HashMap<String, CompositionPlacement> = HashMap::from([
        placement("sidebar", [0.0, 40.0, 0.0, 0.0], false),
        placement("toolbar", [0.0, 0.0, 0.0, 300.0], true),
    ]);
    assert_eq!(
        dom_overlays(&names, &overlays),
        vec![
            DOMOverlay {
                insets: Insets {
                    left: 0.0,
                    top: 0.0,
                    right: 0.0,
                    bottom: 300.0,
                },
                visible: true,
            },
            DOMOverlay {
                insets: Insets {
                    left: 0.0,
                    top: 40.0,
                    right: 0.0,
                    bottom: 0.0,
                },
                visible: false,
            },
        ],
        "a view overlay does not reach the native surface with its declared insets and visibility"
    );
}

// The scale of a raster is a number the platform measured. One that JSON cannot carry refuses the observation with its
// path in the application log, never a trace event with null, and the composition goes on (docs/spec/hosts.md#rules).
#[test]
fn a_raster_scale_json_cannot_carry_refuses_its_observation_with_its_path() {
    let _trace = crate::performance::test_trace();
    let surface = "tab-raster-scale-not-finite";
    let key = (surface.to_string(), "probe".to_string());
    for scale in [f64::NAN, f64::INFINITY] {
        let raster = crate::platform::Raster {
            width: 10,
            height: 10,
            scale,
        };
        super::observe_raster(&key, "configured", "test", Some(&raster));
    }
    assert_eq!(
        crate::event_record::buffered_fields_of("host.trace.image.raster", surface),
        Vec::<serde_json::Value>::new(),
        "a raster scale JSON cannot carry is stored as a trace event"
    );
    let refusals: Vec<String> = crate::event_record::buffered_host_error_texts("performance trace")
        .into_iter()
        .filter(|text| text.contains("image.raster.scale"))
        .collect();
    assert_eq!(
        refusals.len(),
        2,
        "each refused observation enters the application log with its path: {refusals:?}"
    );

    let raster = crate::platform::Raster {
        width: 10,
        height: 10,
        scale: 2.0,
    };
    super::observe_raster(&key, "configured", "test", Some(&raster));
    let scales: Vec<_> =
        crate::event_record::buffered_fields_of("host.trace.image.raster", surface)
            .into_iter()
            .map(|fields| fields["scale"].clone())
            .collect();
    assert_eq!(
        scales,
        [serde_json::json!(2.0)],
        "a finite raster scale is stored as it is"
    );
}
