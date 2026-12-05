use super::*;

// An object body gives its member error and the members of its member image, with one decode of the body and one of the image
// (docs/spec/sidecars.md#messages).
// contract: sidecars.message-body.object-gives-its-error-and-image-members
#[test]
fn an_object_body_gives_its_error_and_the_members_of_its_image() {
    let before = message_decodes();
    let body = MessageBody::read(r#"{"error":"refused","image":{"name":"frame","width":640}}"#);
    let decodes = message_decodes() - before;
    assert!(
        decodes >= 2,
        "the read made {decodes} decodes, want the body and its image"
    );
    assert_eq!(body.error.map(RawValue::get), Some(r#""refused""#));
    assert_eq!(
        body.image_member("name").map(RawValue::get),
        Some(r#""frame""#)
    );
    assert_eq!(body.image_member("width").map(RawValue::get), Some("640"));
    assert_eq!(
        body.image.as_ref().map(|(raw, _)| raw.get()),
        Some(r#"{"name":"frame","width":640}"#)
    );
}

// A body that is not an object holds neither an error nor an image and keeps its text as written.
// contract: sidecars.message-body.non-object-keeps-its-text
#[test]
fn a_body_that_is_not_an_object_holds_neither_an_error_nor_an_image() {
    for raw in [r#""text""#, "[1,2]", "7", "null"] {
        let body = MessageBody::read(raw);
        assert_eq!(body.raw, raw);
        assert!(body.error.is_none(), "{raw}: the body holds an error");
        assert!(body.image.is_none(), "{raw}: the body holds an image");
    }
}

// An image member that is not an object is malformed: the body keeps it as written and holds no image members.
// contract: sidecars.message-body.non-object-image-is-malformed
#[test]
fn an_image_that_is_not_an_object_is_malformed() {
    let body = MessageBody::read(r#"{"image":"frame"}"#);
    let (raw, members) = body
        .image
        .as_ref()
        .expect("the body holds its image as written");
    assert_eq!(raw.get(), r#""frame""#);
    assert!(members.is_none(), "a text image has members");
    assert!(body.image_member("name").is_none());
}

// A message line is a JSON object, counted as one decode; a line of another type is an error.
// contract: sidecars.message-line.is-an-object
#[test]
fn a_message_line_is_an_object() {
    let before = message_decodes();
    let line = br#"{"surface":"tab","body":{"a":1},"cids":["c1"]}"#;
    let members = decode_members(line).unwrap();
    assert!(message_decodes() > before, "the line was not counted");
    assert_eq!(
        members.get("surface").map(|value| value.get()),
        Some(r#""tab""#)
    );
    assert_eq!(
        members.get("body").map(|value| value.get()),
        Some(r#"{"a":1}"#)
    );
    assert_eq!(
        members.get("cids").map(|value| value.get()),
        Some(r#"["c1"]"#)
    );
    assert!(
        decode_members(br#"["surface"]"#).is_err(),
        "a line that is an array was decoded"
    );
}
