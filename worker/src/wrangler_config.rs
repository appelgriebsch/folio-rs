//! Focused, dependency-free configuration tests for the Wrangler files.
//!
//! These tests read `wrangler.toml` and `wrangler.local.toml` with
//! `include_str!` and assert the structural properties that the deploy
//! workflow and the ADR depend on. They intentionally avoid a TOML parser:
//! the Python `tomllib` step in CI covers full syntax validation.

#[cfg(test)]
mod tests {
    const WRANGLER: &str = include_str!("../wrangler.toml");
    const WRANGLER_LOCAL: &str = include_str!("../wrangler.local.toml");

    /// Returns the top-level section of `wrangler.toml`: everything before
    /// the first line that starts with `[env.`. The top level must stay inert.
    fn top_level_section(config: &str) -> &str {
        match config.find("\n[env.") {
            Some(index) => &config[..index + 1],
            None => config,
        }
    }

    /// Returns the block that starts at a line beginning with `header` and
    /// ends at the next line that starts with `[`.
    fn header_block<'a>(config: &'a str, header: &str) -> &'a str {
        let needle = format!("\n{header}");
        let start = config
            .find(&needle)
            .unwrap_or_else(|| panic!("missing section {header}"))
            + 1;
        let rest = &config[start + header.len()..];
        let end = rest
            .find("\n[")
            .map(|index| start + header.len() + index + 1)
            .unwrap_or(config.len());
        &config[start..end]
    }

    #[test]
    fn top_level_is_inert_folio_inert() {
        let top = top_level_section(WRANGLER);
        assert!(
            top.contains("name = \"folio-inert\""),
            "top level must be named folio-inert"
        );
        assert!(
            !top.contains("[browser]"),
            "top level must not bind BROWSER"
        );
        assert!(
            !top.contains("[[ratelimits]]"),
            "top level must not bind GENERATE_LIMIT"
        );
        assert!(
            !top.contains("[[kv_namespaces]]"),
            "top level must not bind LIST"
        );
    }

    #[test]
    fn production_env_is_named_folio_with_public_urls() {
        let block = header_block(WRANGLER, "[env.production]");
        assert!(
            block.contains("name = \"folio\""),
            "production Worker must be named folio"
        );
        assert!(
            block.contains("workers_dev = true"),
            "production must set workers_dev = true"
        );
    }

    #[test]
    fn production_binds_browser_rate_limit_and_list() {
        assert!(
            WRANGLER.contains("[env.production.browser]"),
            "production must bind BROWSER"
        );
        assert!(
            WRANGLER.contains("[[env.production.ratelimits]]"),
            "production must bind GENERATE_LIMIT"
        );
        assert!(
            WRANGLER.contains("[[env.production.kv_namespaces]]"),
            "production must bind LIST"
        );
        assert!(
            WRANGLER.contains("namespace_id = \"1003\""),
            "production GENERATE_LIMIT must use namespace 1003"
        );
        assert!(
            WRANGLER.contains("REPLACE_WITH_PRODUCTION_LIST_NAMESPACE_ID"),
            "production must reference the production LIST namespace placeholder"
        );
    }

    #[test]
    fn no_preview_blocks_or_preview_urls() {
        assert!(
            !WRANGLER.contains("[env.production.previews"),
            "preview blocks must be absent"
        );
        assert!(
            !WRANGLER.contains("preview_urls"),
            "preview_urls must be absent"
        );
        assert!(
            !WRANGLER.contains("REPLACE_WITH_STAGING_LIST_NAMESPACE_ID"),
            "staging LIST namespace placeholder must be absent"
        );
        assert!(
            !WRANGLER.contains("namespace_id = \"1002\""),
            "staging GENERATE_LIMIT namespace 1002 must be absent"
        );
    }

    #[test]
    fn no_separate_staging_environment() {
        assert!(
            !WRANGLER.contains("[env.staging]"),
            "the separate [env.staging] block must be removed"
        );
        assert!(
            !WRANGLER.contains("folio-staging"),
            "no folio-staging Worker name may remain"
        );
    }

    #[test]
    fn local_config_defines_folio_local() {
        assert!(
            WRANGLER_LOCAL.contains("name = \"folio-local\""),
            "local config must be named folio-local"
        );
        assert!(
            WRANGLER_LOCAL.contains("[browser]"),
            "local config must bind BROWSER"
        );
        assert!(
            WRANGLER_LOCAL.contains("namespace_id = \"1001\""),
            "local GENERATE_LIMIT must use namespace 1001"
        );
        assert!(
            WRANGLER_LOCAL.contains("REPLACE_WITH_LIST_NAMESPACE_ID"),
            "local config must reference the local LIST namespace placeholder"
        );
    }

    #[test]
    fn local_config_has_no_env_blocks() {
        assert!(
            !WRANGLER_LOCAL.contains("[env."),
            "local config must not define named environments"
        );
    }
}
