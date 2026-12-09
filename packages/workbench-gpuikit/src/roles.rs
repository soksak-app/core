//! The role definitions of a window ([agent roles](../../../docs/spec/agent-roles.md#role-definitions)): the host stores them in
//! `roles.json`, checks each change and counts the changes, so the window holds the role status that the host answers through
//! `workspace {kind: rolesStatus}` as the status `core.roles`, and the commands `core.role.define` and `core.role.remove` send their
//! change to the host through `workspace {kind: roleDefine}` and `workspace {kind: roleDefinitionRemove}`.

use serde_json::{Value, json};

use crate::{
    commands::ShellCommand,
    shell::Model,
    tab_errors::{ROLE_FAILURE_PREFIX, role_failed},
};

/// TAB_ROLE is the status of the role of a tab, which a request reads on the surface of the tab
/// ([tab role state](../../../docs/spec/agent-roles.md#tab-role-state)).
pub const TAB_ROLE: &str = "core.tab.role";

/// no_role returns the role status of a tab without a role, which a tab shows until the host answered the read of its stored record.
pub fn no_role() -> Value {
    json!({"role": null, "generation": null, "state": null, "seq": 0, "fingerprint": null, "path": null})
}

/// start_role returns the agent role that the params of `core.layout.open` give the tab that it adds, None for params without the
/// member `params.role` or with null, and refuses another value than a text with `role <value> is not an agent role identifier`
/// ([start parameters](../../../docs/spec/agent-roles.md#start-parameters)).
pub fn start_role(params: &Value) -> Result<Option<String>, String> {
    match params["params"].get("role") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(role)) => Ok(Some(role.clone())),
        Some(role) => Err(format!("role {role} is not an agent role identifier")),
    }
}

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

    /// tab_role returns the status `core.tab.role` of the surface of tab: the role status that the host answered last for the tab, or
    /// the status of a tab without a role before the host answered the first read of its stored record.
    pub fn tab_role(&self, tab: &str) -> Value {
        // default: a tab whose role the host has not answered has the no-role status.
        self.tab_roles.get(tab).cloned().unwrap_or_else(no_role)
    }

    /// role_unread returns whether the window holds no role status of tab and reads none, so that a read of the status of its surface
    /// starts the read of its stored record.
    pub fn role_unread(&self, tab: &str) -> bool {
        !self.tab_roles.contains_key(tab) && !self.roles_reading.contains(tab)
    }

    /// role_read takes read, the answer of the read `workspace {kind: role}` of the stored role of tab: the role status of the tab,
    /// or an error that shows at the status.
    pub fn role_read(&mut self, tab: &str, read: Result<Value, String>) {
        self.roles_reading.remove(tab);
        match read {
            Ok(status) => {
                self.tab_roles.insert(tab.to_string(), status);
            }
            Err(error) => self.fail(TAB_ROLE, error),
        }
    }

    /// role_written takes answer, the answer of the role write of command for tab, `rolePut` with the role role or
    /// `roleConfirm`: an answered status is the role status of the tab, and a role write removes the earlier role failure of the
    /// tab; an error that the surface reported itself stays. An error is the error that the request of command answers. A refused
    /// `rolePut` also shows the failure as the error of the tab, or in the error display of the window for a tab that no layout of
    /// the window holds ([failures of a role](../../../docs/spec/agent-roles.md#failures-of-a-role)).
    pub fn role_written(
        &mut self,
        command: &str,
        tab: &str,
        role: Option<&str>,
        answer: Result<Value, String>,
    ) {
        let error = match answer {
            Ok(status) => {
                if role.is_some()
                    && self
                        .tab_error(tab)
                        .is_some_and(|error| error.text.starts_with(ROLE_FAILURE_PREFIX))
                {
                    self.set_tab_error(tab, None);
                }
                self.tab_roles.insert(tab.to_string(), status.clone());
                // An open answers the tab that it placed, which it holds already.
                if command != "core.layout.open" {
                    self.answers.insert(command.to_string(), status);
                }
                return;
            }
            Err(error) => error,
        };
        if let Some(role) = role {
            let failure = role_failed(role, &error);
            match self.held_tabs().iter().any(|held| held["id"] == tab) {
                true => self.set_tab_error(tab, Some(failure)),
                false => self.fail(command, failure.text),
            }
        }
        self.request_errors.insert(command.to_string(), error);
    }
}
