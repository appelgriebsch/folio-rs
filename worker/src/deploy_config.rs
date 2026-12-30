#[cfg(test)]
mod tests {
    const DEPLOY: &str = include_str!("../../.github/workflows/deploy.yml");

    fn block(start: &str, end: &str) -> &'static str {
        let start = DEPLOY.find(start).unwrap();
        let remainder = &DEPLOY[start..];
        let end = remainder.find(end).unwrap();
        &remainder[..end]
    }

    #[test]
    fn production_shell_fails_on_errors() {
        let block = block(
            "      - name: Deploy production\n",
            "      - name: Smoke production\n",
        );
        assert!(block.contains("set -euo pipefail"));
        assert!(block.contains("if ! grep -oE -m1"));
        assert!(!block.contains("| head -1"));
    }

    #[test]
    fn production_waits_for_root_and_worker_tests() {
        let production = &DEPLOY[DEPLOY.find("  production:\n").unwrap()..];
        assert!(production.contains("    needs: [test, worker]\n"));

        let test = block("  test:\n", "  worker:\n");
        assert!(test.contains("      - run: cargo test --locked\n"));

        let worker = block("  worker:\n", "  production:\n");
        assert!(worker
            .contains("      - run: cargo test --locked\n        working-directory: worker\n"));
    }

    #[test]
    fn deployment_concurrency_is_target_wide() {
        assert!(
            !DEPLOY.contains("  staging:\n"),
            "staging job must be absent"
        );
        assert!(
            !DEPLOY.contains("group: deploy-staging\n"),
            "deploy-staging concurrency group must be absent"
        );

        let production = &DEPLOY[DEPLOY.find("  production:\n").unwrap()..];
        assert!(production.contains("      group: deploy-production\n"));
        assert!(!DEPLOY.contains("group: deploy-staging-${{ github.ref }}"));
        assert!(!DEPLOY.contains("group: deploy-production-${{ github.ref }}"));
    }
}
