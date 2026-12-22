//! Language-owned phrases and literals that smell detectors consult.

#[derive(Debug)]
pub struct SmellWording {
    /// Characters besides alphanumerics and `_` that identifiers may contain.
    pub identifier_extra_chars: &'static [char],
    /// Named structure replacing loose maps (`loose_typing`, `data_clump`).
    pub structure: &'static str,
    /// Named structure replacing positional tuples (`tuple_packing`).
    pub grouped_value: &'static str,
    /// Closed set of string categories (`literal_membership`).
    pub category: &'static str,
    /// Replacement for boolean flags (`boolean_blindness`).
    pub options: &'static str,
    /// Advice for a param typed as the safe top type (`loose_typing`).
    pub safe_top_advice: &'static str,
    /// Idiomatic string fallback syntax (`magic_string_default`).
    pub fallback_example: &'static str,
    /// Advice for a string fallback (`magic_string_default`).
    pub fallback_advice: &'static str,
    /// Placeholder words treated as missing-value sentinels (`magic_string_default`).
    pub sentinel_words: &'static [&'static str],
    /// Error handler clause name (`swallowed_error_sentinel`).
    pub handler_clause: &'static str,
    /// Advice for a handler that swallows its error (`swallowed_error_sentinel`).
    pub swallowed_error_advice: &'static str,
    /// Function names a framework calls by spelling, so copies are not helpers (`sibling_helper_redefinition`).
    pub framework_names: &'static [&'static str],
    /// Member-name prefixes of a test double's own API (`mocked_subject`).
    pub double_api_prefixes: &'static [&'static str],
    /// Name prefixes of functions that check a result (`mocked_subject`).
    pub assertion_prefixes: &'static [&'static str],
    /// Test file name affixes around the subject's name (`mocked_subject`).
    pub test_file_prefix: &'static str,
    pub test_file_suffix: &'static str,
    /// Accessors that read a markup tag name (`literal_membership`).
    pub markup_names: &'static [&'static str],
    /// Values the language or its platform defines, not kinds of the project (`repeated_kind_dispatch`).
    pub platform_kinds: &'static [&'static str],
    /// Mutators counted as writes on top of the shared list (`name_promise_mismatch`).
    pub write_methods: &'static [&'static str],
    /// Sigils that mark a private name, skipped before a read prefix (`name_promise_mismatch`).
    pub private_name_prefixes: &'static [char],
}

/// Missing-value placeholders shared by languages without `null`/`undefined` literals.
pub(crate) const SENTINEL_WORDS: &[&str] =
    &["n/a", "na", "none", "unknown", "tbd", "-", "--", "?", "??"];

/// String-fallback advice shared by languages with an optional type.
pub(crate) const FALLBACK_ADVICE: &str =
    "prefer a tighter contract with an optional string value or a dedicated default";
