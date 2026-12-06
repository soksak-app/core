//! The role definitions of a window ([agent roles](../../../docs/spec/agent-roles.md#role-definitions)): the host stores them in
//! `roles.json`, checks each change and counts the changes, so the window holds the role status that the host answers through
//! `workspace {kind: rolesStatus}` as the status `core.roles`, and the commands `core.role.define` and `core.role.remove` send their
//! change to the host through `workspace {kind: roleDefine}` and `workspace {kind: roleDefinitionRemove}`.

use serde_json::{Value, json};

use crate::{commands::ShellCommand, shell::Model};

impl Model {
    /// role_request returns the request `workspace` of the role command command with params: `roleDefine {id, entry}` with the
    /// members of params but `id` as the entry for `core.role.define`, and `roleDefinitionRemove {id}` for `core.role.remove`. The
    /// host checks the identifier and the definition with the texts of the role definitions; the window refuses only an identifier
    /// that is no text, which no request can carry.
    pub fn role_request(&self, command: ShellCommand, params: &Value) -> Result<Value, String> {
        let command_name = command.name();
        let Some(id) = params["id"].as_str() else {
            return Err(format!(
                "{command_name}: id is {}, not a role identifier",
                params["id"]
            ));
        };
        match command {
            ShellCommand::RoleDefine => {
                let mut entry = params.as_object().cloned().ok_or_else(|| {
                    format!("{command_name}: the parameters {params} are no object")
                })?;
                entry.remove("id");
                Ok(json!({"kind": "roleDefine", "id": id, "entry": entry}))
            }
            ShellCommand::RoleRemove => Ok(json!({"kind": "roleDefinitionRemove", "id": id})),
            _ => Err(format!("{command_name} is no role command")),
        }
    }

    /// take_roles takes read, the answer of the role status read, and returns whether the status changed. An answer that is no role
    /// status `{seq, roles}` is the error of the read, and an error that the status did not hold before shows at `core.roles`.
    pub fn take_roles(&mut self, read: Result<Value, String>) -> bool {
        let read =
            read.and_then(
                |status| match (status["seq"].is_u64(), status["roles"].is_array()) {
                    (true, true) => Ok(status),
                    _ => Err(format!(
                        "rolesStatus answered {status}, which is no role status {{seq, roles}}"
                    )),
                },
            );
        if self.roles.as_ref() == Some(&read) {
            return false;
        }
        if let Err(error) = &read {
            self.fail("core.roles", error.clone());
        }
        self.roles = Some(read);
        true
    }

    /// roles_status returns the status `core.roles`: the role status that the host answered last, or the error of its read.
    pub fn roles_status(&self) -> Result<Value, String> {
        match &self.roles {
            Some(read) => read.clone(),
            None => Err("the roles are read before the host answered".to_string()),
        }
    }
}
