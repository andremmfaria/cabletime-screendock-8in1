//! Pure SDDL (Security Descriptor Definition Language) string formatting for the Windows
//! control pipe's per-user security descriptor. No `windows-sys` import and no `cfg(windows)`
//! anywhere in this module: the only Windows-specific input, a SID string such as
//! `S-1-5-21-...-1001`, is already a plain string by the time it reaches here, so the format
//! logic builds and is unit tested on every platform, including this repo's Linux build hosts.
//! Only the real `ConvertSidToStringSidW` and `ConvertStringSecurityDescriptorToSecurityDescriptorW`
//! calls that produce and consume that string are `cfg(windows)`, in `pipe.rs`.

/// Builds the SDDL string for a security descriptor whose DACL grants `GENERIC_ALL` to `sid`
/// only: `D:` starts the DACL, `P` marks it protected so nothing is inherited onto it, and the
/// single `(A;;GA;;;sid)` ACE allows (`A`) generic-all (`GA`) access to `sid`, with no object
/// types and no inheritance flags. No other ACE is present, so no other principal, including
/// SYSTEM or the built-in Administrators group, is granted access by this descriptor; the
/// daemon and its control clients always run as the same desktop user, so neither is needed.
// On every non-Windows target this function's only caller is this file's own cfg-free tests
// below; pipe.rs (cfg(windows)) is the real caller everywhere else. dead_code only sees "no
// caller outside tests" on those targets, not that one exists on the target that matters.
#[cfg_attr(not(windows), allow(dead_code))]
pub(super) fn current_user_only_sddl(sid: &str) -> String {
    format!("D:P(A;;GA;;;{sid})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grants_generic_all_to_the_given_sid_and_nobody_else() {
        let sddl = current_user_only_sddl("S-1-5-21-111111111-222222222-333333333-1001");
        assert_eq!(
            sddl,
            "D:P(A;;GA;;;S-1-5-21-111111111-222222222-333333333-1001)"
        );
    }

    #[test]
    fn well_known_sid_forms_round_trip_unescaped() {
        // SID strings hold only ASCII digits and hyphens starting with "S-"; nothing this
        // module emits ever needs escaping for the SDDL grammar.
        for sid in ["S-1-5-18", "S-1-5-19", "S-1-5-32-544"] {
            assert_eq!(current_user_only_sddl(sid), format!("D:P(A;;GA;;;{sid})"));
        }
    }
}
