/// `None` fields are wildcards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirewallRule {
    pub allow: bool,
    pub port: Option<u16>,
    pub source: Option<String>,
    pub destination: Option<String>,
}

impl FirewallRule {
    #[must_use]
    pub fn matches(&self, source: &str, port: u16, destination: &str) -> bool {
        self.port.is_none_or(|rule_port| rule_port == port)
            && self
                .source
                .as_deref()
                .is_none_or(|rule_source| rule_source == source)
            && self
                .destination
                .as_deref()
                .is_none_or(|rule_destination| rule_destination == destination)
    }
}

#[must_use]
pub fn has_firewall_permission(
    active: bool,
    rules: &[FirewallRule],
    source: &str,
    port: u16,
    destination: &str,
) -> bool {
    if !active {
        return true;
    }

    let mut has_deny_rule = false;
    let mut has_allow_rule = false;

    for rule in rules {
        if rule.matches(source, port, destination) {
            if rule.allow {
                has_allow_rule = true;
            } else {
                has_deny_rule = true;
            }
        }
    }

    !has_deny_rule || has_allow_rule
}
