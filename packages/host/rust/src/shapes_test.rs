use super::{ShapeRequest, check};

/// A valid shape of id, changed by change.
fn shape(id: &str, change: impl FnOnce(&mut serde_json::Value)) -> ShapeRequest {
    let mut request = serde_json::json!({
        "id": id, "rect": {"x": 1.0, "y": 2.0, "w": 30.0, "h": 40.0}, "radius": 4.0, "lineWidth": 1.0,
        "fill": [255.0, 0.0, 0.0, 1.0], "line": [0.0, 0.0, 0.0, 0.5],
    });
    change(&mut request);
    serde_json::from_value(request).expect("the shape request")
}

// The shapes of a window are checked before any is drawn: each needs an identifier of its own, finite geometry, a rectangle that is
// not empty, a radius and a line width that are finite numbers from 0, and colors of sRGB channels from 0 to 255 with an opacity
// from 0 to 1.
// contract: surfaces.shapes.are-checked-before-drawing
#[test]
fn the_shapes_are_checked_before_drawing() {
    assert_eq!(check(&[shape("a", |_| {}), shape("b", |_| {})]), Ok(()));
    let nan = {
        let mut valid = shape("a", |_| {});
        valid.rect.x = f64::NAN;
        valid
    };
    for (shapes, want) in [
        (vec![shape("", |_| {})], "shape \"\" is empty or repeated"),
        (
            vec![shape("a", |_| {}), shape("a", |_| {})],
            "shape \"a\" is empty or repeated",
        ),
        (
            vec![nan],
            "shape \"a\" geometry must contain finite numbers",
        ),
        (
            vec![shape("a", |s| s["rect"]["w"] = 0.0.into())],
            "shape \"a\" rectangle is empty",
        ),
        (
            vec![shape("a", |s| s["radius"] = (-1.0).into())],
            "shape \"a\" radius -1 is not a finite number from 0",
        ),
        (
            vec![shape("a", |s| s["lineWidth"] = (-2.5).into())],
            "shape \"a\" line width -2.5 is not a finite number from 0",
        ),
        (
            vec![shape("a", |s| {
                s["fill"] = serde_json::json!([255.0, 0.0, 0.0, 2.0])
            })],
            "shape \"a\" fill [255 0 0 2] is not an sRGB color",
        ),
        (
            vec![shape("a", |s| {
                s["line"] = serde_json::json!([256.0, 0.5, 0.0, 1.0])
            })],
            "shape \"a\" line [256 0.5 0 1] is not an sRGB color",
        ),
    ] {
        assert_eq!(
            check(&shapes),
            Err(want.to_string()),
            "the shapes {shapes:?}"
        );
    }
}
