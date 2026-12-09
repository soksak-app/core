use super::shadow_pixels;

// The alpha of each pixel of each case of docs/spec/cases/layer-shadow.json is the alpha that the shadow host draws, as the Go host
// draws it.
// contract: surface-host.a-layer-host-has-rounded-corners-and-a-shadow-host
#[test]
fn the_shadow_of_a_layer_host_has_the_alpha_of_each_case() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/spec/cases/layer-shadow.json"
    );
    let file: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(path).expect("layer-shadow.json is readable"),
    )
    .expect("layer-shadow.json is JSON");
    let cases = file["cases"].as_array().expect("cases is a list");
    assert!(!cases.is_empty(), "layer-shadow.json has no case");
    let number = |value: &serde_json::Value| value.as_i64().expect("a whole number") as i32;
    let mut failures = Vec::new();
    for case in cases {
        let name = case["name"].as_str().expect("a case has a name");
        let width = number(&case["width"]);
        let pixels = shadow_pixels(
            width,
            number(&case["height"]),
            case["scale"].as_f64().expect("a case has a scale"),
        );
        for want in case["pixels"].as_array().expect("pixels is a list") {
            let (x, y) = (number(&want["x"]), number(&want["y"]));
            let alpha = want["alpha"].as_u64().expect("an alpha byte") as u32;
            let got = pixels[(y * width + x) as usize] >> 24;
            if got != alpha {
                failures.push(format!(
                    "{name}: the alpha at {x}, {y} is {got}, want {alpha}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
