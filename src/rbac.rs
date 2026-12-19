#![allow(dead_code)]
use parking_lot::RwLock;
use std::collections::HashMap;

/// Permissions available in the RBAC system.
#[derive(Clone, PartialEq)]
pub(crate) enum Permission {
    /// Read access to all resources.
    Read,
    /// Write access to all resources.
    Write,
    /// Delete access to all resources.
    Delete,
    /// Unrestricted administrative access.
    Admin,
    /// Read access to a specific namespace.
    NamespaceRead(String),
    /// Write access to a specific namespace.
    NamespaceWrite(String),
    /// Delete access to a specific namespace (FIND-301). When a role does not
    /// declare it, [`Permission::NamespaceWrite`] still covers delete.
    NamespaceDelete(String),
}

/// Read vs write access for namespace-scoped checks (D2: replaces `write: bool`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AccessMode {
    Read,
    Write,
    /// Delete: requires `NamespaceDelete(ns)`, falling back to
    /// `NamespaceWrite(ns)` for roles that predate the per-action split
    /// (FIND-301 compatibility).
    Delete,
}

/// Configuration for a single role.
#[derive(Clone)]
pub(crate) struct RoleConfig {
    /// Permissions assigned to this role.
    pub permissions: Vec<Permission>,
}

/// Role-based access control manager.
pub(crate) struct Rbac {
    /// Map of role names to their configurations.
    roles: RwLock<HashMap<String, RoleConfig>>,
}

impl Rbac {
    /// Create a new empty RBAC instance.
    pub fn new() -> Self {
        Self {
            roles: RwLock::new(HashMap::new()),
        }
    }

    /// Add a role with the given permissions.
    pub fn add_role(&self, name: &str, permissions: Vec<Permission>) {
        self.roles
            .write()
            .insert(name.to_string(), RoleConfig { permissions });
    }

    pub fn has_permission(&self, role: &str, permission: &Permission) -> bool {
        let roles = self.roles.read();
        match roles.get(role) {
            Some(config) => {
                if config.permissions.contains(&Permission::Admin) {
                    return true;
                }
                config.permissions.contains(permission)
            }
            None => false,
        }
    }

    pub fn can_access_namespace(&self, role: &str, namespace: &str, mode: AccessMode) -> bool {
        let roles = self.roles.read();
        match roles.get(role) {
            Some(config) => {
                config.permissions.contains(&Permission::Admin)
                    || namespace_granted(&config.permissions, namespace, mode)
            }
            None => false,
        }
    }
}

/// True when `permissions` grant `mode` on `namespace`.
///
/// FIND-301: delete is per-action when declared (`NamespaceDelete`) and falls
/// back to `NamespaceWrite` otherwise, so a role that never declared delete
/// keeps deleting exactly as before. The fallback is per namespace on purpose:
/// adding a delete grant for one namespace never narrows another.
fn namespace_granted(permissions: &[Permission], namespace: &str, mode: AccessMode) -> bool {
    match mode {
        AccessMode::Read => permissions.contains(&Permission::NamespaceRead(namespace.to_string())),
        AccessMode::Write => {
            permissions.contains(&Permission::NamespaceWrite(namespace.to_string()))
        }
        AccessMode::Delete => {
            let ns = namespace.to_string();
            permissions.contains(&Permission::NamespaceDelete(ns.clone()))
                || permissions.contains(&Permission::NamespaceWrite(ns))
        }
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;

    fn setup_rbac() -> Rbac {
        let rbac = Rbac::new();
        rbac.add_role("admin", vec![Permission::Admin]);
        rbac.add_role("reader", vec![Permission::Read]);
        rbac.add_role("writer", vec![Permission::Read, Permission::Write]);
        rbac.add_role(
            "ns_admin",
            vec![
                Permission::NamespaceRead("team".into()),
                Permission::NamespaceWrite("team".into()),
            ],
        );
        rbac
    }

    #[test]
    fn test_rbac_new_has_no_permissions() {
        let rbac = Rbac::new();
        assert!(!rbac.has_permission("anyone", &Permission::Read));
    }

    #[test]
    fn test_rbac_admin_has_all_permissions() {
        let rbac = setup_rbac();
        assert!(rbac.has_permission("admin", &Permission::Read));
        assert!(rbac.has_permission("admin", &Permission::Write));
        assert!(rbac.has_permission("admin", &Permission::Delete));
        assert!(rbac.has_permission("admin", &Permission::Admin));
    }

    #[test]
    fn test_rbac_reader_has_read_only() {
        let rbac = setup_rbac();
        assert!(rbac.has_permission("reader", &Permission::Read));
        assert!(!rbac.has_permission("reader", &Permission::Write));
    }

    #[test]
    fn test_rbac_writer_has_read_and_write() {
        let rbac = setup_rbac();
        assert!(rbac.has_permission("writer", &Permission::Read));
        assert!(rbac.has_permission("writer", &Permission::Write));
        assert!(!rbac.has_permission("writer", &Permission::Delete));
    }

    #[test]
    fn test_rbac_unknown_role_denies() {
        let rbac = setup_rbac();
        assert!(!rbac.has_permission("unknown", &Permission::Read));
    }

    #[test]
    fn test_rbac_can_access_namespace_read() {
        let rbac = setup_rbac();
        assert!(rbac.can_access_namespace("ns_admin", "team", AccessMode::Read));
        assert!(!rbac.can_access_namespace("ns_admin", "other", AccessMode::Read));
    }

    #[test]
    fn test_rbac_can_access_namespace_write() {
        let rbac = setup_rbac();
        assert!(rbac.can_access_namespace("ns_admin", "team", AccessMode::Write));
        assert!(!rbac.can_access_namespace("ns_admin", "other", AccessMode::Write));
    }

    #[test]
    fn test_rbac_admin_can_access_any_namespace() {
        let rbac = setup_rbac();
        assert!(rbac.can_access_namespace("admin", "anything", AccessMode::Write));
        assert!(rbac.can_access_namespace("admin", "anything", AccessMode::Read));
        assert!(rbac.can_access_namespace("admin", "anything", AccessMode::Delete));
    }

    #[test]
    fn test_rbac_can_access_namespace_delete_explicit_grant() {
        // FIND-301: an explicit NamespaceDelete grant authorizes delete on
        // that namespace only — and grants nothing for read/write.
        let rbac = Rbac::new();
        rbac.add_role(
            "ns_deleter",
            vec![Permission::NamespaceDelete("team".into())],
        );
        assert!(rbac.can_access_namespace("ns_deleter", "team", AccessMode::Delete));
        assert!(!rbac.can_access_namespace("ns_deleter", "other", AccessMode::Delete));
        assert!(!rbac.can_access_namespace("ns_deleter", "team", AccessMode::Write));
    }

    #[test]
    fn test_rbac_can_access_namespace_delete_falls_back_to_write() {
        // FIND-301 compat: a role that does not declare NamespaceDelete keeps
        // deleting through NamespaceWrite, so pre-existing credentials never
        // lose capabilities.
        let rbac = Rbac::new();
        rbac.add_role("ns_writer", vec![Permission::NamespaceWrite("team".into())]);
        assert!(rbac.can_access_namespace("ns_writer", "team", AccessMode::Delete));
        assert!(!rbac.can_access_namespace("ns_writer", "other", AccessMode::Delete));
    }

    #[test]
    fn test_rbac_can_access_namespace_delete_denied_for_read_only() {
        let rbac = Rbac::new();
        rbac.add_role("ns_reader", vec![Permission::NamespaceRead("team".into())]);
        assert!(!rbac.can_access_namespace("ns_reader", "team", AccessMode::Delete));
    }

    #[test]
    fn test_rbac_reader_cannot_access_namespace() {
        let rbac = setup_rbac();
        assert!(!rbac.can_access_namespace("reader", "team", AccessMode::Read));
    }
}
