//! Shared deployment vocabulary for INM-MONITOR.
#![forbid(unsafe_code)]

pub mod observation;
/// The installation profile selected by the operator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeploymentMode {
    /// Collect locally without requiring a second host.
    #[default]
    Standalone,
    /// Observe only the configured panel API.
    RemotePanel,
    /// Accept observations from enrolled agents.
    Distributed,
}

#[cfg(test)]
mod tests {
    use super::DeploymentMode;

    #[test]
    fn default_installation_is_standalone() {
        assert_eq!(DeploymentMode::default(), DeploymentMode::Standalone);
    }
}
