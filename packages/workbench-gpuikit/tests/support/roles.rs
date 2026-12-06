//! The role status of a test host without roles, which a window reads when it opens
//! ([role status](../../../../docs/spec/agent-roles.md#role-status)).

use serde_json::{Value, json};

/// is_read returns whether the host call name with argument is the role status read `workspace {kind: rolesStatus}`.
pub fn is_read(name: &str, argument: &Value) -> bool {
    name == "workspace" && argument["kind"] == "rolesStatus"
}

/// status returns the role status of a host without roles.
pub fn status() -> Value {
    json!({"seq": 0, "roles": []})
}
