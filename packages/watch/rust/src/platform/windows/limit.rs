//! The descriptor limit on Windows: Windows bounds the handles of a process by its handle table, which grows with the handles, and
//! has no soft limit of open handles that a process raises, so there is nothing to raise.

pub(crate) fn raise_descriptor_limit() -> Result<(), String> {
    Ok(())
}
