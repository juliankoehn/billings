pub fn self_update_allowed(
    env: impl Fn(&str) -> Option<String>,
    exists: impl Fn(&str) -> bool,
) -> bool {
    let set = |k: &str| env(k).is_some_and(|v| !v.is_empty());
    let in_cluster = set("KUBERNETES_SERVICE_HOST");
    let in_container = set("container") || exists("/.dockerenv") || exists("/run/.containerenv");
    !(in_cluster || in_container || set("BILLINGS_NO_UPDATE"))
}
#[cfg(test)]
mod tests {
    use super::*;

    fn run(vars: &[(&str, &str)], files: &[&str]) -> bool {
        self_update_allowed(
            |k| {
                vars.iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| v.to_string())
            },
            |p| files.contains(&p),
        )
    }

    #[test]
    fn desktop_updates_itself() {
        assert!(run(&[], &[]));
    }

    #[test]
    fn kubernetes_and_containers_do_not() {
        assert!(!run(&[("KUBERNETES_SERVICE_HOST", "10.0.0.1")], &[]));
        assert!(!run(&[], &["/.dockerenv"]));
        assert!(!run(&[], &["/run/.containerenv"]));
        assert!(!run(&[("container", "podman")], &[]));
    }

    #[test]
    fn can_be_switched_off_explicitly() {
        assert!(!run(&[("BILLINGS_NO_UPDATE", "1")], &[]));
    }
}
